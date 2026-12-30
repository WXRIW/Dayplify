import Foundation
import Security

enum Credentials {
    private static func match(_ profile: String? = nil) -> [String: Any] {
        var query: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: (Bundle.main.bundleIdentifier ?? "Dayplify") + ".sessions"
        ]
        if let profile { query[kSecAttrAccount as String] = profile }
        return query
    }

    private static func check(_ status: OSStatus) throws {
        if status != errSecSuccess {
            throw DayplifyError(String(localized: "Cannot access the keychain (\(String(status)))."))
        }
    }

    static func read() throws -> [Login] {
        var query = match()
        query[kSecReturnAttributes as String] = true
        query[kSecMatchLimit as String] = kSecMatchLimitAll
        var result: CFTypeRef?
        let status = SecItemCopyMatching(query as CFDictionary, &result)
        if status == errSecItemNotFound { return [] }
        try check(status)
        let invalid = DayplifyError(String(localized: "Could not read the sync settings."))
        guard let items = result as? [[String: Any]] else { throw invalid }
        return try items.map { item -> Login in
            guard let profile = item[kSecAttrAccount as String] as? String else { throw invalid }
            try Workspaces.validate(profile)
            var query = match(profile)
            query[kSecReturnData as String] = true
            var value: CFTypeRef?
            try check(SecItemCopyMatching(query as CFDictionary, &value))
            guard let data = value as? Data,
                  let login = try? JSONDecoder().decode(Login.self, from: data),
                  profile == login.profile else { throw invalid }
            return login
        }.sorted { ($0.username, $0.url) < ($1.username, $1.url) }
    }

    static func save(_ login: Login) throws {
        try Workspaces.validate(login.profile)
        let match = Self.match(login.profile)
        var values: [String: Any] = [kSecValueData as String: try JSONEncoder().encode(login)]
        #if os(iOS)
        values[kSecAttrAccessible as String] = kSecAttrAccessibleWhenUnlockedThisDeviceOnly
        #endif
        let status = SecItemUpdate(match as CFDictionary, values as CFDictionary)
        if status == errSecItemNotFound {
            try check(SecItemAdd(match.merging(values) { _, new in new } as CFDictionary, nil))
        } else {
            try check(status)
        }
    }

    static func remove(_ login: Login) throws {
        let status = SecItemDelete(match(login.profile) as CFDictionary)
        if status != errSecItemNotFound { try check(status) }
    }
}
