import XCTest

#if os(macOS)
private extension XCUIElement {
    func tap() { click() }
}
#endif

final class WorkspaceTests: XCTestCase {
    private let app = XCUIApplication()

    override func setUpWithError() throws {
        continueAfterFailure = false
        app.launchEnvironment["DAYPLIFY_TEST_RUN"] = UUID().uuidString
        let english = name.contains("testEnglish")
        app.launchArguments = ["-AppleLanguages", english ? "(en)" : "(zh-Hans)", "-AppleLocale", english ? "en_US" : "zh_CN"]
        #if os(iOS)
        if name.contains("LargeText") {
            app.launchArguments += ["-UIPreferredContentSizeCategoryName", "UICTContentSizeCategoryAccessibilityL"]
        }
        #endif
        app.launch()
    }

    func testEnglishMyDay() {
        if !element("quick-title").waitForExistence(timeout: 3) {
            app.staticTexts["My Day"].firstMatch.tap()
        }
        XCTAssertTrue(app.staticTexts["Focus on your day"].firstMatch.waitForExistence(timeout: 6))
        add("Travel checklist")
        XCTAssertTrue(element("open-Travel checklist").waitForExistence(timeout: 5))
        checkTaskControls("Travel checklist")
        element("open-Travel checklist").tap()
        let field = element("new-step")
        XCTAssertTrue(field.waitForExistence(timeout: 5))
        let close = element("cancel-task")
        let save = element("save-task")
        XCTAssertTrue(close.isHittable)
        XCTAssertFalse(save.exists)
        field.tap()
        field.typeText("Check reservations")
        XCTAssertTrue(save.waitForExistence(timeout: 5))
        XCTAssertTrue(close.isHittable && save.isHittable)
        XCTAssertEqual(close.frame.midY, save.frame.midY, accuracy: 2)
        XCTAssertLessThanOrEqual(close.frame.maxX, save.frame.minX)
        element("add-step").tap()
        let step = element("step-toggle-Check reservations")
        XCTAssertTrue(step.waitForExistence(timeout: 5))
        XCTAssertTrue(step.label.contains("Complete step."))
        XCTAssertTrue(step.label.contains("Check reservations"))
        XCTAssertEqual(step.frame.midX, element("add-step").frame.midX, accuracy: 2)
        XCTAssertFalse(save.exists)
        XCTAssertTrue(close.isHittable)
        #if os(macOS)
        let toggle = element("editor-toggle")
        XCTAssertTrue(toggle.isHittable)
        XCTAssertEqual(step.frame.midX, toggle.frame.midX, accuracy: 2)
        XCTAssertEqual(toggle.frame.midY, element("editor-star").frame.midY, accuracy: 2)
        if !app.sheets.firstMatch.exists {
            XCTAssertTrue(element("new-group").isHittable)
            XCTAssertTrue(element("workspace-settings").isHittable)
        }
        #endif
    }

    private func checkTaskControls(_ title: String) {
        let toggle = element("toggle-" + title)
        let star = element("star-" + title)
        XCTAssertEqual(toggle.frame.midY, star.frame.midY, accuracy: 2)
        let input = element("quick-title")
        XCTAssertEqual(input.frame.midY, element("quick-save").frame.midY, accuracy: 2)
        XCTAssertEqual(input.frame.midY, element("quick-due").frame.midY, accuracy: 2)
        #if os(macOS)
        let heading = element("list-title").frame
        let text = element("open-" + title).frame
        XCTAssertLessThan(heading.maxY, toggle.frame.minY)
        // The heading starts at the card edge. The checkbox should sit halfway
        // between that edge and the first character of the task title.
        XCTAssertEqual(toggle.frame.midX - heading.minX, text.minX - toggle.frame.midX, accuracy: 2)
        XCTAssertEqual(toggle.frame.midX, element("quick-new").frame.midX, accuracy: 2)
        XCTAssertEqual(text.minX, input.frame.minX, accuracy: 2)
        XCTAssertEqual(star.frame.midX, element("quick-save").frame.midX, accuracy: 2)
        XCTAssertGreaterThanOrEqual(input.frame.width, 80)
        XCTAssertLessThanOrEqual(input.frame.maxX, element("quick-due").frame.minX)
        #else
        for control in [toggle, star] {
            let frame = control.frame
            XCTAssertGreaterThanOrEqual(frame.width, 44)
            // On iOS 18, subtracting fractional screen coordinates can yield
            // 43.99999999999994 for a 44 pt control. Allow one ULP at the lower edge.
            XCTAssertGreaterThanOrEqual(frame.height, 44 - frame.maxY.ulp)
        }
        let label = element("open-" + title).frame
        let cell = app.cells.containing(.any, identifier: "toggle-" + title).firstMatch.frame
        // Each 44 pt target has a 4 pt outer inset. A second list inset
        // would shift every row together and still pass the alignment checks.
        let leading = toggle.frame.midX - cell.minX
        XCTAssertEqual(leading, 26, accuracy: 1)
        XCTAssertEqual(label.minX - toggle.frame.midX, leading, accuracy: 1)
        XCTAssertEqual(cell.maxX - star.frame.midX, leading, accuracy: 1)
        XCTAssertLessThanOrEqual(toggle.frame.maxX, label.minX)
        XCTAssertLessThanOrEqual(label.maxX, star.frame.minX)
        #endif
    }

    private func element(_ id: String) -> XCUIElement {
        app.descendants(matching: .any).matching(identifier: id).firstMatch
    }

    private func showToday() {
        if !element("quick-title").waitForExistence(timeout: 3) {
            let today = app.staticTexts["我的一天"].firstMatch
            XCTAssertTrue(today.waitForExistence(timeout: 5))
            today.tap()
        }
        XCTAssertTrue(element("quick-title").waitForExistence(timeout: 6))
    }

    private func add(_ title: String) {
        let input = element("quick-title")
        input.tap()
        input.typeText(title)
        let submit = element("quick-save")
        XCTAssertTrue(submit.isEnabled)
        XCTAssertTrue(submit.isHittable, "The keyboard must leave the Add button accessible.")
        submit.tap()
        XCTAssertTrue(element("open-" + title).waitForExistence(timeout: 5))
    }

    func testCreateEditCompleteAndReopen() {
        showToday()
        add("周五前提交报销")
        add("给阳台上的薄荷浇水")
        add("整理读书会笔记")
        element("star-周五前提交报销").tap()
        element("toggle-给阳台上的薄荷浇水").tap()
        element("open-周五前提交报销").tap()
        let title = element("edit-title")
        XCTAssertTrue(title.waitForExistence(timeout: 5))
        let field = element("new-step")
        XCTAssertTrue(field.waitForExistence(timeout: 5))
        field.tap()
        field.typeText("核对发票")
        element("add-step").tap()
        let step = element("step-toggle-核对发票")
        XCTAssertTrue(step.waitForExistence(timeout: 5))
        XCTAssertTrue(step.label.contains("完成步骤。"))
        XCTAssertTrue(step.label.contains("核对发票"))
        step.tap()
        XCTAssertTrue(element("step-toggle-核对发票").label.contains("将步骤标记为未完成"))
        XCTAssertTrue(element("step-toggle-核对发票").label.contains("核对发票"))
        XCTAssertFalse(element("save-task").exists)
        let dismiss = element("cancel-task")
        XCTAssertTrue(dismiss.waitForExistence(timeout: 5))
        dismiss.tap()
        XCTAssertTrue(element("quick-title").waitForExistence(timeout: 5))
        app.terminate()
        app.launch()
        showToday()
        XCTAssertTrue(element("open-周五前提交报销").waitForExistence(timeout: 6))
        XCTAssertTrue(element("toggle-给阳台上的薄荷浇水").label.contains("未完成"))
        XCTAssertTrue(element("star-周五前提交报销").label.contains("删除重要标记"))
        // The extra progress label and filled star must not shift the task columns.
        XCTAssertEqual(element("open-周五前提交报销").frame.minX,
                       element("open-整理读书会笔记").frame.minX, accuracy: 2)
        XCTAssertEqual(element("star-周五前提交报销").frame.midX,
                       element("star-整理读书会笔记").frame.midX, accuracy: 2)
        checkTaskControls("周五前提交报销")
        let group = element("completed-group")
        let completed = element("toggle-给阳台上的薄荷浇水")
        XCTAssertEqual(completed.frame.midX, element("toggle-周五前提交报销").frame.midX, accuracy: 2)
        XCTAssertEqual(element("open-给阳台上的薄荷浇水").frame.minX,
                       element("open-周五前提交报销").frame.minX, accuracy: 2)
        XCTAssertEqual(element("star-给阳台上的薄荷浇水").frame.midX,
                       element("star-周五前提交报销").frame.midX, accuracy: 2)
        #if os(iOS)
        XCTAssertEqual(completed.value as? String, "1")
        #endif
        group.tap()
        XCTAssertFalse(completed.exists)
        group.tap()
        XCTAssertTrue(completed.waitForExistence(timeout: 4))
        #if os(iOS)
        completed.tap()
        XCTAssertEqual(completed.value as? String, "0")
        #endif
        element("open-周五前提交报销").tap()
        XCTAssertTrue(app.buttons["核对发票"].firstMatch.waitForExistence(timeout: 5))
        XCTAssertTrue(element("step-toggle-核对发票").label.contains("将步骤标记为未完成"))
        XCTAssertTrue(element("add-step").waitForExistence(timeout: 5))
        XCTAssertEqual(element("step-toggle-核对发票").frame.midX, element("add-step").frame.midX, accuracy: 2)
    }

    func testEnglishSettings() { checkSettings("Settings and Import", "Username") }
    func testChineseSettings() { checkSettings("设置与导入", "用户名") }

    private func showSettings(_ label: String) {
        #if os(macOS)
        app.typeKey(",", modifierFlags: .command)
        #else
        let menu = element("list-menu")
        if !menu.waitForExistence(timeout: 3) {
            app.staticTexts[label == "设置与导入" ? "我的一天" : "My Day"].firstMatch.tap()
        }
        XCTAssertTrue(menu.waitForExistence(timeout: 5))
        menu.tap()
        app.buttons[label].firstMatch.tap()
        #endif
        XCTAssertTrue(element("settings-accounts").waitForExistence(timeout: 5))
    }

    private func checkSettings(_ label: String, _ username: String) {
        showSettings(label)
        XCTAssertTrue(element("settings-add-account").exists)
        XCTAssertFalse(element("settings-username").exists)
        element("settings-accounts").tap()
        XCTAssertTrue(element("settings-sync-status").waitForExistence(timeout: 5))
        element("settings-add-account").tap()
        let field = app.textFields["settings-username"].firstMatch
        XCTAssertTrue(field.waitForExistence(timeout: 5))
        #if os(iOS)
        XCTAssertEqual(field.placeholderValue, username)
        #endif
        XCTAssertTrue(app.secureTextFields.firstMatch.exists)
        #if os(iOS)
        let server = element("settings-server")
        XCTAssertTrue(server.isHittable && field.isHittable)
        server.tap()
        server.typeText("https://example.invalid\n")
        field.typeText("preview\n")
        XCTAssertEqual(field.value as? String, "preview")
        XCTAssertTrue(app.secureTextFields.firstMatch.isHittable)
        #endif
        let english = username == "Username"
        goBackInSettings(english ? "Add an Account" : "添加账号")
        XCTAssertTrue(element("settings-sync-status").waitForExistence(timeout: 5))
        goBackInSettings(english ? "Accounts and Sync" : "账号与同步")
        XCTAssertTrue(element("settings-accounts").waitForExistence(timeout: 5))
        #if os(iOS)
        element("settings-done").tap()
        XCTAssertTrue(element("list-menu").waitForExistence(timeout: 5))
        XCTAssertTrue(element("list-menu").isHittable)
        #endif
    }

    private func goBackInSettings(_ title: String) {
        #if os(macOS)
        let window = app.windows.firstMatch
        let back = window.toolbars.buttons.firstMatch
        XCTAssertTrue(back.waitForExistence(timeout: 4))
        XCTAssertTrue(back.isHittable)
        XCTAssertLessThan(back.frame.midX, window.frame.minX + window.frame.width / 3)
        XCTAssertLessThan(back.frame.midY, window.frame.minY + 44)
        #else
        let bar = app.navigationBars[title].firstMatch
        let back = bar.buttons.firstMatch
        XCTAssertTrue(back.waitForExistence(timeout: 4))
        XCTAssertTrue(back.isHittable)
        XCTAssertLessThan(back.frame.midX, bar.frame.midX)
        #endif
        back.tap()
    }

    func testImportSettings() {
        showSettings("设置与导入")
        element("settings-import").tap()
        XCTAssertTrue(element("settings-microsoft-sign-in").waitForExistence(timeout: 5))
        XCTAssertTrue(element("settings-choose-file").waitForExistence(timeout: 5))
        XCTAssertFalse(element("settings-confirm-import").exists)
        goBackInSettings("从 To Do 导入")
        XCTAssertTrue(element("settings-import").waitForExistence(timeout: 5))
    }

    func testAboutSettings() {
        showSettings("设置与导入")
        let about = element("settings-about")
        let copy = element("settings-copy-version")
        #if os(iOS)
        if !copy.exists || !copy.isHittable { app.swipeUp() }
        #endif
        XCTAssertTrue(about.waitForExistence(timeout: 5))
        XCTAssertTrue(copy.exists && copy.isEnabled && copy.isHittable)
        XCTAssertEqual(about.frame.midX, copy.frame.midX, accuracy: 2)
        XCTAssertGreaterThan(copy.frame.midY, about.frame.maxY)
    }

    func testEnglishSidebarSelection() {
        for title in ["Important", "Tasks", "Recently Deleted"] {
            #if os(macOS)
            let link = app.buttons[title].firstMatch
            #else
            let link = app.staticTexts[title].firstMatch
            if !link.isHittable { app.navigationBars.buttons.firstMatch.tap() }
            #endif
            XCTAssertTrue(link.waitForExistence(timeout: 5))
            link.tap()
            #if os(macOS)
            XCTAssertEqual(element("list-title").label, title)
            #else
            XCTAssertTrue(app.navigationBars[title].waitForExistence(timeout: 5))
            #endif
        }
    }

    #if os(iOS)
    func testEnglishRestoreRow() { checkRestoreRow() }
    func testEnglishLargeTextRestoreRow() { checkRestoreRow() }

    private func checkRestoreRow() {
        if !element("quick-title").waitForExistence(timeout: 3) {
            app.staticTexts["My Day"].firstMatch.tap()
        }
        let title = "Confirm the return train and book the last two seats"
        add(title)
        app.terminate()
        app.launch()
        let task = element("open-" + title)
        XCTAssertTrue(task.waitForExistence(timeout: 5))
        let titleX = task.frame.minX
        task.press(forDuration: 0.8)
        let delete = app.buttons["Delete"].firstMatch
        XCTAssertTrue(delete.waitForExistence(timeout: 5))
        delete.tap()
        XCTAssertTrue(task.waitForNonExistence(timeout: 5))
        let trash = app.staticTexts["Recently Deleted"].firstMatch
        if !trash.isHittable { app.navigationBars.buttons.firstMatch.tap() }
        XCTAssertTrue(trash.waitForExistence(timeout: 5))
        trash.tap()
        let restore = app.buttons["Restore"].firstMatch
        guard restore.waitForExistence(timeout: 5) else {
            return XCTFail("Restore button missing after opening Recently Deleted")
        }
        let row = app.staticTexts[title].firstMatch
        XCTAssertTrue(row.exists)
        // On iPad the sidebar can change the task column's origin.
        if app.frame.width < 600 {
            XCTAssertEqual(row.frame.minX, titleX, accuracy: 2)
        }
        XCTAssertGreaterThanOrEqual(restore.frame.height, 44)
        XCTAssertFalse(restore.frame.intersects(row.frame))
        restore.tap()
        XCTAssertTrue(restore.waitForNonExistence(timeout: 5))
    }

    func testEnglishLargeTextQuickEntry() {
        let field = element("quick-title")
        if !field.waitForExistence(timeout: 3) {
            app.staticTexts["My Day"].firstMatch.tap()
        }
        XCTAssertTrue(field.waitForExistence(timeout: 5))
        let date = element("quick-due")
        date.tap()
        app.buttons["Tomorrow"].firstMatch.tap()
        let task = "Check train connections"
        field.tap()
        field.typeText(task)
        let submit = element("quick-save")
        XCTAssertTrue(submit.isHittable)
        XCTAssertFalse(app.staticTexts["Focus on your day"].firstMatch.exists)
        // The system date menu can expose a separate inner button on iOS 18.
        // Reopen it from the visible label and change the date with the keyboard up.
        date.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5)).tap()
        let today = app.buttons["Today"].firstMatch
        XCTAssertTrue(today.waitForExistence(timeout: 4))
        today.tap()
        XCTAssertEqual(field.value as? String, task)
        submit.tap()
        let row = element("open-" + task)
        XCTAssertTrue(row.waitForExistence(timeout: 5))
        app.terminate()
        app.launch()
        XCTAssertTrue(row.waitForExistence(timeout: 5))
        element("toggle-" + task).tap()
        let completed = element("completed-group")
        XCTAssertTrue(completed.waitForExistence(timeout: 5))
        XCTAssertGreaterThanOrEqual(completed.frame.height, 44)
        XCTAssertGreaterThanOrEqual(row.frame.minX - completed.frame.minX, -2)
        completed.tap()
        XCTAssertFalse(row.exists)
    }

    func testEmptyListLandscape() {
        showToday()
        let device = XCUIDevice.shared
        defer { device.orientation = .portrait }
        device.orientation = .landscapeLeft
        let input = element("quick-title")
        XCTAssertTrue(input.waitForExistence(timeout: 5))
        input.tap()
        input.typeText("送快递")
        XCTAssertTrue(element("quick-save").isHittable)
        device.orientation = .portrait
        XCTAssertTrue(input.waitForExistence(timeout: 5))
        XCTAssertEqual(input.value as? String, "送快递")
    }

    func testEnglishSuggestionsAndSearch() {
        if !element("quick-title").waitForExistence(timeout: 3) {
            app.staticTexts["My Day"].firstMatch.tap()
        }
        let entry = element("quick-title")
        XCTAssertTrue(entry.waitForExistence(timeout: 5))
        let suggestions = element("list-suggestions")
        XCTAssertTrue(suggestions.isHittable)
        suggestions.tap()
        let close = element("suggestions-close")
        XCTAssertTrue(close.waitForExistence(timeout: 5))
        close.tap()
        add("Travel checklist")
        entry.tap()
        entry.typeText("Draft")
        let search = app.searchFields.firstMatch
        if search.exists && search.isHittable {
            search.tap()
        } else {
            let button = app.buttons["Search"].firstMatch
            XCTAssertTrue(button.waitForExistence(timeout: 5))
            button.tap()
        }
        XCTAssertTrue(search.waitForExistence(timeout: 5))
        search.typeText("checklist")
        XCTAssertTrue(element("open-Travel checklist").waitForExistence(timeout: 5))
        XCTAssertFalse(entry.exists)
        let closeSearch = app.buttons.matching(NSPredicate(format: "label ==[c] 'close' OR label ==[c] 'cancel'")).firstMatch
        if closeSearch.exists {
            closeSearch.tap()
        } else {
            // Regular-width iPad search stays in the toolbar.
            search.buttons["Clear text"].tap()
        }
        XCTAssertTrue(entry.waitForExistence(timeout: 5))
        XCTAssertEqual(entry.value as? String, "Draft")
        XCTAssertTrue(entry.isHittable)
    }

    func testRotateWithUnsavedTask() {
        showToday()
        add("旅行计划")
        element("open-旅行计划").tap()
        let title = element("edit-title")
        XCTAssertTrue(title.waitForExistence(timeout: 5))
        title.tap()
        title.typeText("2027")
        let edited = title.value as? String
        XCTAssertTrue(edited?.contains("2027") == true)
        let device = XCUIDevice.shared
        defer { device.orientation = .portrait }
        for orientation in [UIDeviceOrientation.landscapeLeft, .portrait] {
            device.orientation = orientation
            XCTAssertTrue(title.waitForExistence(timeout: 5))
            XCTAssertEqual(title.value as? String, edited)
            XCTAssertEqual(app.buttons.matching(identifier: "save-task").count, 1)
            XCTAssertTrue(element("save-task").isHittable)
        }
        element("save-task").tap()
        XCTAssertTrue(element("open-" + (edited ?? "")).waitForExistence(timeout: 5))
    }

    func testNewGroupFromSidebar() {
        let create = element("new-group")
        if !create.waitForExistence(timeout: 3) {
            app.navigationBars.buttons.firstMatch.tap()
        }
        XCTAssertTrue(create.waitForExistence(timeout: 5))
        create.tap()
        let alert = app.alerts.firstMatch
        XCTAssertTrue(alert.waitForExistence(timeout: 4))
        let save = alert.buttons["save-group"].firstMatch
        XCTAssertFalse(save.isEnabled)
        alert.textFields.firstMatch.typeText("出行")
        save.tap()
        let group = element("list-group-出行")
        let addList = element("new-list-in-group-出行")
        XCTAssertTrue(addList.waitForExistence(timeout: 5))
        group.tap()
        XCTAssertFalse(addList.exists)
        group.tap()
        XCTAssertTrue(addList.waitForExistence(timeout: 5))
        addList.tap()
        XCTAssertTrue(alert.waitForExistence(timeout: 4))
        alert.textFields.firstMatch.typeText("机票")
        alert.buttons["save-list"].firstMatch.tap()
        XCTAssertTrue(app.staticTexts["列表为空"].firstMatch.waitForExistence(timeout: 6))
    }

    func testNewListFromSidebar() {
        let create = element("new-list")
        if !create.waitForExistence(timeout: 3) {
            app.navigationBars.buttons.firstMatch.tap()
        }
        XCTAssertTrue(create.waitForExistence(timeout: 5))
        create.tap()
        let alert = app.alerts.firstMatch
        XCTAssertTrue(alert.waitForExistence(timeout: 4))
        let save = alert.buttons["save-list"].firstMatch
        XCTAssertFalse(save.isEnabled)
        let listTitle = "📚 周末采购"
        alert.textFields.firstMatch.typeText(listTitle)
        XCTAssertTrue(save.isEnabled)
        save.tap()
        XCTAssertTrue(app.staticTexts["列表为空"].firstMatch.waitForExistence(timeout: 6))
        element("quick-due").tap()
        app.buttons["明天"].firstMatch.tap()
        add("周末早餐的燕麦和牛奶")
        XCTAssertTrue(app.staticTexts["明天"].firstMatch.waitForExistence(timeout: 4))
        // The iPad keyboard can cover the toolbar while the sidebar is still visible.
        // Look for the list row itself, excluding the detail navigation title.
        let list = app.collectionViews.descendants(matching: .any)
            .matching(NSPredicate(format: "label == %@", listTitle)).firstMatch
        if !list.exists { app.navigationBars.buttons.firstMatch.tap() }
        XCTAssertTrue(list.waitForExistence(timeout: 5))
    }
    #endif
}
