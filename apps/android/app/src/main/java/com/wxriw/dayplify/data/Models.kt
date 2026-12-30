package com.wxriw.dayplify.data

import java.text.BreakIterator
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.util.UUID
import org.json.JSONArray
import org.json.JSONObject

const val INBOX = "inbox"
const val TODAY = "today"
const val IMPORTANT = "important"
const val PLANNED = "planned"
const val ALL = "all"
const val COMPLETED = "completed"
const val TRASH = "trash"
const val SUGGESTIONS = "suggestions"

fun json(vararg fields: Pair<String, Any?>) = JSONObject().apply {
    fields.forEach { (key, value) -> put(key, value ?: JSONObject.NULL) }
}

fun JSONObject.text(name: String) = if (isNull(name)) null else getString(name)
fun JSONArray.objects() = List(length()) { getJSONObject(it) }

data class Step(val key: String, val title: String, val done: Boolean, val created: Long) {
    fun fields() = json("title" to title, "done" to done, "created" to created)
}
data class Attachment(val key: String, val name: String, val hash: String, val size: Long)
data class ListIcon(val emoji: String, val label: String)

// One in-memory identity per workspace visit. Imported records can have the
// same ID and revision in two accounts, and A -> B -> A can be coalesced by
// StateFlow when the activity is stopped.
class WorkspaceSession(val profile: String, val visit: UUID = UUID.randomUUID()) {
    fun accepts(origin: WorkspaceSession, item: Item? = null): Boolean =
        origin === this && (item == null || item.owner === this)
}

class Item(raw: JSONObject, internal val owner: WorkspaceSession? = null) {
    val id = raw.getString("id")
    val heads = raw.getJSONObject("heads")
    // A concurrent rename or reopen may replay before a newer unrelated
    // change, leaving the record timestamp unchanged.
    val widgetVersion get() = owner?.visit.toString() + ":" + heads.text("title").orEmpty() + ":" + heads.text("done").orEmpty()
    val fields = raw.getJSONObject("fields")
    val created = raw.getLong("created")
    val updated = raw.getLong("updated")
    val completedAt = if (raw.isNull("completed_at")) null else Instant.ofEpochMilli(raw.getLong("completed_at"))
    val deletedAt = raw.optLong("deleted_at")
    val deleted = fields.optBoolean("deleted")
    val title = fields.optString("title")
    val listIcon = raw.optJSONObject("list_icon")?.let { ListIcon(it.getString("emoji"), it.getString("label")) }
    val list = fields.text("list") ?: INBOX
    val notes = fields.optString("notes")
    val star = fields.optBoolean("star")
    val done = fields.optBoolean("done")
    val due = fields.text("due")?.let { runCatching { LocalDate.parse(it) }.getOrNull() }
    val reminder = fields.text("remind")?.let { runCatching { Instant.parse(it) }.getOrNull() }
    val conflicts = raw.optJSONArray("conflicts")?.objects().orEmpty()
    val steps = children("step:").map { (key, v) ->
        Step(key, v.getString("title"), v.getBoolean("done"), v.optLong("created"))
    }.sortedBy { it.created }
    val files = children("file:").map { (key, v) ->
        Attachment(key, v.getString("name"), v.getString("hash"), v.getLong("size"))
    }

    private fun children(prefix: String) = fields.keys().asSequence()
        .filter { it.startsWith(prefix) && !fields.isNull(it) }
        .map { it to fields.getJSONObject(it) }.toList()

    fun inDay(today: LocalDate): Boolean =
        fields.text("day") == today.toString() ||
            (due == today && fields.text("excluded_day") != today.toString())

    fun matches(query: String) = title.contains(query, true) || notes.contains(query, true) ||
        steps.any { it.title.contains(query, true) } || files.any { it.name.contains(query, true) }
}

fun dayChange(add: Boolean, today: LocalDate) = json(
    "day" to if (add) today.toString() else null,
    "excluded_day" to if (add) null else today.toString()
)

internal const val SHARED_TITLE_LIMIT = 800
internal fun sharedTitle(text: String): String {
    if (text.length <= SHARED_TITLE_LIMIT) return text
    val characters = BreakIterator.getCharacterInstance().apply { setText(text) }
    return text.substring(0, characters.preceding(SHARED_TITLE_LIMIT + 1))
}

// Null follows the due date without pinning the task to My Day.
fun newTask(title: String, list: String, date: LocalDate?, today: LocalDate, addToDay: Boolean?, star: Boolean) =
    json("title" to title.trim(), "list" to list, "star" to star, "due" to date?.toString()).apply {
        if (addToDay == true) put("day", today.toString())
        if (addToDay == false && date == today) put("excluded_day", today.toString())
    }

enum class SortOrder { NEWEST, DUE, STAR, NAME }

class Snapshot(raw: JSONObject = JSONObject(), val profile: String = OFFLINE, val accounts: List<Account> = emptyList(),
               val owner: WorkspaceSession = WorkspaceSession(profile)) {
    val account = accounts.singleOrNull { it.profile == profile }
    private fun items(raw: JSONObject, key: String) = raw.optJSONArray(key)?.objects().orEmpty().map { Item(it, owner) }
    val tasks = items(raw, "tasks").sortedByDescending { it.created }
    val allLists = items(raw, "lists").sortedBy { it.created }
    val lists = allLists.filterNot { it.deleted }
    val groups = items(raw, "groups").filterNot { it.deleted }.sortedBy { it.created }
    private val groupsById = groups.associateBy { it.id }
    // A list can arrive before its group or still refer to a disbanded group.
    fun groupOf(list: Item) = list.fields.text("group")?.let { groupsById[it] }
    private val listsByGroup = lists.groupBy { groupOf(it)?.id }
    fun listsIn(group: Item?) = listsByGroup[group?.id].orEmpty()
    val cached = raw.optJSONArray("cached")?.let { array -> List(array.length()) { array.getString(it) }.toSet() }.orEmpty()
    val pending = raw.optInt("pending")
    val waiting = raw.optInt("waiting")
    val server = raw.text("server")
    private val deletedLists = allLists.filter { it.deleted }.associateBy { it.id }
    fun deletedParent(task: Item) = deletedLists[task.list]
    val active = tasks.filterNot { it.deleted || it.list in deletedLists }
    private val listsById = lists.associateBy { it.id }
    fun listName(key: String) = listsById[key]?.title
    fun listIcon(key: String) = listsById[key]?.listIcon
    fun listKey(item: Item) = item.list.takeIf { it in listsById } ?: INBOX
    // Count all custom lists in one pass, including tasks whose list has not synced yet.
    val openCounts = active.asSequence().filterNot { it.done }.groupingBy(::listKey).eachCount()
    fun visible(view: String, today: LocalDate, query: String? = null, order: SortOrder = SortOrder.NEWEST): List<Item> {
        if (query == null && view == TRASH) {
            val cutoff = Instant.now().minusSeconds(30 * 86400L).toEpochMilli()
            return (tasks + allLists).filter { it.deleted && it.deletedAt >= cutoff }.sortedByDescending { it.deletedAt }
        }
        val rows = active.filter {
            when {
                query != null -> it.matches(query.trim())
                view == TODAY -> it.inDay(today)
                view == IMPORTANT -> it.star
                view == PLANNED -> it.due != null || it.reminder != null
                view == COMPLETED -> it.done
                view == ALL -> true
                view == SUGGESTIONS -> !it.done && !it.inDay(today)
                else -> listKey(it) == view
            }
        }
        return when (order) {
            SortOrder.NEWEST -> rows // Filtering preserves creation order.
            SortOrder.STAR -> rows.sortedByDescending { it.star }
            SortOrder.DUE -> rows.sortedBy { it.due ?: it.reminder?.atZone(ZoneId.systemDefault())?.toLocalDate() ?: LocalDate.MAX }
            SortOrder.NAME -> rows.sortedBy { it.title.lowercase() }
        }
    }
}
