use icu_properties::{
    CodePointSetData,
    props::{Emoji, EmojiModifier, EmojiPresentation},
};
use unicode_segmentation::UnicodeSegmentation;

#[derive(serde::Serialize)]
pub(crate) struct ListIcon<'a> {
    emoji: &'a str,
    label: &'a str,
}

impl<'a> ListIcon<'a> {
    pub(crate) fn from_title(title: &'a str) -> Option<Self> {
        let emoji = title.graphemes(true).next()?;
        let first = emoji.chars().next()?;
        if !CodePointSetData::new::<Emoji>().contains(first) || emoji.contains('\u{fe0e}') {
            return None;
        }
        // Digits, # and * have the Emoji property even outside keycap sequences.
        let is_icon = if first.is_ascii() {
            emoji.ends_with('\u{20e3}')
        } else {
            CodePointSetData::new::<EmojiPresentation>().contains(first)
                || emoji.contains(['\u{fe0f}', '\u{200d}'])
                || emoji
                    .chars()
                    .skip(1)
                    .any(|c| CodePointSetData::new::<EmojiModifier>().contains(c))
        };
        is_icon.then(|| Self {
            emoji,
            label: title[emoji.len()..].trim_start(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_one_whole_emoji_and_only_the_following_space() {
        for (title, icon, label) in [
            ("📚 阅读", "📚", "阅读"),
            ("🎮游戏", "🎮", "游戏"),
            ("👩🏽‍💻　工作  安排", "👩🏽‍💻", "工作  安排"),
            ("👨‍👩‍👧‍👦 家庭", "👨‍👩‍👧‍👦", "家庭"),
            ("🇨🇳旅行", "🇨🇳", "旅行"),
            ("❤️  健康", "❤️", "健康"),
            ("✌🏿周末", "✌🏿", "周末"),
            ("1️⃣第一步", "1️⃣", "第一步"),
            ("📚🎮休闲", "📚", "🎮休闲"),
            ("📚", "📚", ""),
        ] {
            let result = ListIcon::from_title(title).unwrap();
            assert_eq!((result.emoji, result.label), (icon, label), "{title}");
        }
    }

    #[test]
    fn leaves_non_emoji_prefixes_and_text_presentation_alone() {
        for title in [
            "",
            "工作",
            "A📚",
            "2027",
            "#计划",
            "*",
            "©版权",
            "☀\u{fe0e}早上",
        ] {
            assert!(ListIcon::from_title(title).is_none(), "{title}");
        }
    }
}
