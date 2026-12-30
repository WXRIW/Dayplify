import Foundation
import UserNotifications

final class Reminders: NSObject, UNUserNotificationCenterDelegate {
    static let shared = Reminders()
    private let center = UNUserNotificationCenter.current()
    private let prefix = "dayplify."
    private var updating: Task<Void, Never>?
    @MainActor private var refillAt: Date?

    @MainActor var needsRefill: Bool {
        guard let refillAt else { return false }
        return refillAt <= .now
    }

    func install() {
        center.delegate = self
    }

    func allow() async throws -> Bool {
        try await center.requestAuthorization(options: [.alert, .sound])
    }

    @MainActor
    func clear() {
        updating?.cancel()
        refillAt = nil
        center.removeAllPendingNotificationRequests()
        center.removeAllDeliveredNotifications()
    }

    // Cancel obsolete requests without touching delivered notifications or
    // rescheduling unchanged ones. Queue the nearest dates first.
    @MainActor
    func reconcile(_ snapshot: Snapshot, workspace: String, onError: @escaping @MainActor (String?) -> Void) {
        let prior = updating
        prior?.cancel()
        updating = Task {
            // Cancellation cannot retract an in-flight add. Finish its cleanup
            // before comparing pending requests for a newer snapshot.
            await prior?.value
            guard !Task.isCancelled else { return }
            let prefix = self.prefix + workspace + "."
            let (desired, nextRefill) = snapshot.reminderQueue(at: .now)
            let status = await center.notificationSettings().authorizationStatus
            guard !Task.isCancelled else { return }
            let ids = Set(desired.map { prefix + $0.0.id })
            let existing = await center.pendingNotificationRequests()
            guard !Task.isCancelled else { return }
            let obsolete = existing.map(\.identifier).filter { $0.hasPrefix(self.prefix) && !ids.contains($0) }
            if !obsolete.isEmpty { center.removePendingNotificationRequests(withIdentifiers: obsolete) }
            guard status == .authorized || status == .provisional else {
                refillAt = nil
                onError(desired.isEmpty ? nil : String(localized: "You have upcoming reminders. Allow notifications for Dayplify."))
                return
            }
            refillAt = nextRefill
            do {
                for (task, date) in desired {
                    if Task.isCancelled { return }
                    let id = prefix + task.id
                    if let old = existing.first(where: { $0.identifier == id }),
                       old.content.title == task.title,
                       let time = (old.trigger as? UNCalendarNotificationTrigger)?.nextTriggerDate(),
                       abs(time.timeIntervalSince(date)) < 1 { continue }
                    let content = UNMutableNotificationContent()
                    content.title = task.title
                    content.sound = .default
                    content.userInfo = ["task": task.id, "workspace": workspace]
                    var calendar = Dates.calendar
                    calendar.timeZone = TimeZone(secondsFromGMT: 0)!
                    let components = calendar.dateComponents([.calendar, .timeZone, .year, .month, .day, .hour, .minute, .second], from: date)
                    let trigger = UNCalendarNotificationTrigger(dateMatching: components, repeats: false)
                    try await center.add(UNNotificationRequest(identifier: id, content: content, trigger: trigger))
                    if Task.isCancelled {
                        center.removePendingNotificationRequests(withIdentifiers: [id])
                        return
                    }
                }
                if !Task.isCancelled {
                    onError(nextRefill != nil ? String(localized: "The next 60 reminders are scheduled. Open the app to schedule more.") : nil)
                }
            } catch {
                if !Task.isCancelled { onError(error.localizedDescription) }
            }
        }
    }

    func userNotificationCenter(_ center: UNUserNotificationCenter,
                                willPresent notification: UNNotification) async -> UNNotificationPresentationOptions {
        let workspace = notification.request.content.userInfo["workspace"] as? String
        guard await MainActor.run(body: { Library.shared.workspace == workspace }) else { return [] }
        return [.banner, .sound]
    }

    func userNotificationCenter(_ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse) async {
        let info = response.notification.request.content.userInfo
        if let id = info["task"] as? String, let workspace = info["workspace"] as? String {
            await MainActor.run {
                if Library.shared.workspace == workspace { Library.shared.openTask = id }
            }
        }
    }
}
