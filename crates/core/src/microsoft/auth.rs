//! Microsoft sign-in and authorization code exchange for the system browser.
use super::{CANCELLED, INVALID, SIGN_IN};
use anyhow::{Result, anyhow, bail, ensure};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use reqwest::{Url, blocking::Client};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::io::Read;
use uuid::Uuid;

const CLIENT_ID: &str = "74cd0121-aefb-4b96-96b5-5d41fb95eea9";
const REDIRECT: &str = "msauth.com.wxriw.dayplify://auth";
const SCOPE: &str = "https://graph.microsoft.com/Tasks.Read";
const AUTHORIZE: &str = "https://login.microsoftonline.com/common/oauth2/v2.0/authorize";
const TOKEN: &str = "https://login.microsoftonline.com/common/oauth2/v2.0/token";

pub(super) struct Login {
    state: String,
    verifier: String,
}

impl Login {
    pub(super) fn new() -> Result<Self> {
        let mut bytes = [0u8; 32];
        getrandom::fill(&mut bytes).map_err(|_| anyhow!(SIGN_IN))?;
        Ok(Self {
            verifier: URL_SAFE_NO_PAD.encode(bytes),
            state: Uuid::new_v4().to_string(),
        })
    }

    pub(super) fn url(&self) -> Url {
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(&self.verifier));
        let mut url = Url::parse(AUTHORIZE).expect("static Microsoft URL");
        url.query_pairs_mut().extend_pairs([
            ("client_id", CLIENT_ID),
            ("response_type", "code"),
            ("response_mode", "query"),
            ("redirect_uri", REDIRECT),
            ("scope", SCOPE),
            ("prompt", "select_account"),
            ("state", &self.state),
            ("code_challenge_method", "S256"),
            ("code_challenge", &challenge),
        ]);
        url
    }

    fn code(&self, callback: &str) -> Result<String> {
        ensure!(
            callback.len() <= 32768
                && callback
                    .split_once('?')
                    .is_some_and(|(base, _)| base == REDIRECT)
                && !callback.contains('#')
                && !callback.chars().any(char::is_control),
            INVALID
        );
        let url = Url::parse(callback).map_err(|_| anyhow!(INVALID))?;
        let mut state = None;
        let mut code = None;
        let mut error = None;
        for (key, value) in url.query_pairs() {
            let dest = match key.as_ref() {
                "state" => &mut state,
                "code" => &mut code,
                "error" => &mut error,
                _ => continue,
            };
            ensure!(!value.is_empty() && dest.replace(value).is_none(), INVALID);
        }
        ensure!(state.as_deref() == Some(self.state.as_str()), INVALID);
        match (code, error) {
            (Some(code), None) => Ok(code.into_owned()),
            (None, Some(error)) if error == "access_denied" => bail!(CANCELLED),
            (None, Some(_)) => bail!(SIGN_IN),
            _ => bail!(INVALID),
        }
    }

    pub(super) fn exchange(self, client: &Client, callback: &str) -> Result<Access> {
        let code = self.code(callback)?;
        let response = client
            .post(TOKEN)
            .form(&[
                ("client_id", CLIENT_ID),
                ("grant_type", "authorization_code"),
                ("redirect_uri", REDIRECT),
                ("scope", SCOPE),
                ("code", &code),
                ("code_verifier", &self.verifier),
            ])
            .send()
            .map_err(|_| anyhow!(SIGN_IN))?;
        ensure!(response.status().is_success(), SIGN_IN);
        let mut body = Vec::new();
        response
            .take(65537)
            .read_to_end(&mut body)
            .map_err(|_| anyhow!(SIGN_IN))?;
        ensure!(body.len() <= 65536, SIGN_IN);
        let access: Access = serde_json::from_slice(&body).map_err(|_| anyhow!(SIGN_IN))?;
        ensure!(
            access.token_type.eq_ignore_ascii_case("bearer")
                && !access.access_token.is_empty()
                && access.expires_in > 0,
            SIGN_IN
        );
        Ok(access)
    }
}

#[derive(Deserialize)]
pub(super) struct Access {
    token_type: String,
    pub(super) access_token: String,
    pub(super) expires_in: u64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bridge::execute;
    use serde_json::json;
    use std::collections::HashMap;
    use tempfile::tempdir;

    #[test]
    fn login_binds_pkce_to_one_callback() -> Result<()> {
        let login = Login::new()?;
        let url = login.url();
        let params: HashMap<_, _> = url.query_pairs().collect();
        assert_eq!(
            params["code_challenge"],
            URL_SAFE_NO_PAD.encode(Sha256::digest(&login.verifier))
        );
        assert_eq!(params["code_challenge_method"], "S256");
        assert_eq!(params["redirect_uri"], REDIRECT);
        assert_eq!(params["scope"], SCOPE);
        assert!(!url.as_str().contains(&login.verifier));
        let expected = format!(
            "{REDIRECT}?state={}&code=sample%2Bcode&session_state=ok",
            login.state
        );
        assert_eq!(login.code(&expected)?, "sample+code");
        for bad in [
            expected.replace(REDIRECT, "msauth.com.wxriw.dayplify://auth@other"),
            expected.replace(REDIRECT, "msauth.com.wxriw.dayplify://auth/"),
            expected.replace(&login.state, "wrong"),
            format!("{expected}&st%61te={}", login.state),
            format!("{expected}&code=other"),
            format!("{expected}&error=access_denied"),
            format!("{expected}#fragment"),
        ] {
            assert_eq!(login.code(&bad).unwrap_err().to_string(), INVALID);
        }
        assert_eq!(
            login
                .code(&format!(
                    "{REDIRECT}?state={}&error=access_denied&error_description=private",
                    login.state
                ))
                .unwrap_err()
                .to_string(),
            CANCELLED
        );
        Ok(())
    }

    #[test]
    fn invalid_callback_cannot_be_replayed_or_echoed() -> Result<()> {
        let dir = tempdir()?;
        let root = dir.path();
        let start = execute(json!({"op":"ms_todo_start","root":root}))?;
        let request = json!({"op":"ms_todo_lists","session":start["session"],"root":root,
            "callback":format!("{REDIRECT}?code=private&state=bad"), "language":"en"});
        assert_eq!(
            execute(request.clone()).unwrap_err().to_string(),
            "Invalid Microsoft sign-in response. Sign in again."
        );
        assert_eq!(
            execute(request).unwrap_err().to_string(),
            "Your Microsoft session expired. Sign in again."
        );
        Ok(())
    }
}
