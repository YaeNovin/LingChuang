package io.github.yeanovin.lingchuang

import io.github.yeanovin.lingchuang.bridge.*
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update

data class WorldState(
    val worldId: String = "", val templates: List<TemplateItem> = emptyList(),
    val entities: List<WorldEntity> = emptyList(), val events: List<EventItem> = emptyList(),
    val view: String = "entities", val authorMode: Boolean = false, val query: String = "", val mode: String = "full",
    val hasMore: Boolean = false, val loading: Boolean = false, val error: String? = null, val info: String = "",
    val saving: Boolean = false, val unsaved: Boolean = false, val confirmLeave: Boolean = false,
    val entity: WorldEntity? = null, val assets: List<AssetItem> = emptyList(),
    val types: List<RelationTypeItem> = emptyList(), val relations: List<RelationItem> = emptyList(), val relationFilter: String = "",
    val moreRelations: Boolean = false, val backlinks: List<WorldEntity> = emptyList(), val moreBacklinks: Boolean = false,
    val revisions: List<EntityRevision> = emptyList(), val moreRevisions: Boolean = false, val event: EventItem? = null,
)

class WorldPresenter(private val core: () -> AppClient, private val scope: CoroutineScope) {
    private val mutable = MutableStateFlow(WorldState())
    val state = mutable.asStateFlow()
    private var route = 0L
    private var loadJob: Job? = null
    private suspend fun <T> io(block: () -> T): T = withContext(Dispatchers.IO) { block() }
    private fun action(block: suspend () -> Unit) = scope.launch {
        val expected = route
        try { block() } catch (e: CancellationException) { throw e } catch (e: Exception) {
            if (route == expected) mutable.update { it.copy(error = e.message ?: "世界资料操作失败") }
        }
    }
    fun dismissError() { mutable.update { it.copy(error = null) } }
    fun clear() { route++; loadJob?.cancel(); mutable.value = WorldState() }
    fun openWorld(id: String) {
        if (state.value.worldId == id) return
        clear(); mutable.update { it.copy(worldId = id) }
        action { val templates = io { core().worldTemplates() }; if (state.value.worldId == id) { mutable.update { it.copy(templates = templates) }; refresh() } }
    }
    fun configure(view: String = state.value.view, author: Boolean = state.value.authorMode, query: String = state.value.query, mode: String = state.value.mode) {
        mutable.update { it.copy(view = view, authorMode = author, query = query, mode = mode) }; refresh()
    }
    fun refresh(more: Boolean = false) {
        loadJob?.cancel()
        loadJob = action {
            val before = state.value
            if (before.worldId.isEmpty()) return@action
            mutable.update { it.copy(loading = true) }
            try {
                delay(if (before.query.isEmpty()) 0 else 180)
                if (before.view == "timeline") {
                    val rows = io { core().timeline(before.worldId, before.authorMode, if (more) before.events.lastOrNull()?.entityId ?: "" else "") }
                    mutable.update { it.copy(events = if (more) (it.events + rows).distinctBy { e -> e.entityId } else rows, hasMore = rows.size == 50) }
                } else {
                    val after = if (more) before.entities.lastOrNull()?.id ?: "" else ""
                    val rows = io {
                        if (before.view == "trash") core().entityPage(before.worldId, true, true, after)
                        else core().worldSearch(before.worldId, UnicodeText.requireValid(before.query), before.mode, before.authorMode, after)
                    }
                    mutable.update { it.copy(entities = if (more) (it.entities + rows).distinctBy { e -> e.id } else rows, hasMore = rows.size == 50) }
                }
            } finally { if (currentCoroutineContext().isActive) mutable.update { it.copy(loading = false) } }
        }
    }
    fun create(kind: String, title: String) = action {
        val world = state.value.worldId; val entity = io { core().createEntity(world, kind, UnicodeText.requireValid(title)) }
        if (state.value.worldId == world) { refresh(); openEntity(entity.id) }
    }
    fun setUnsaved(value: Boolean) { mutable.update { if (it.unsaved == value) it else it.copy(unsaved = value) } }
    fun requestClose() { if (state.value.saving) return; if (state.value.unsaved) mutable.update { it.copy(confirmLeave = true) } else closeEntity() }
    fun keepEditing() { mutable.update { it.copy(confirmLeave = false) } }
    fun closeEntity() { route++; mutable.update { it.copy(entity = null, assets = emptyList(), event = null, unsaved = false, confirmLeave = false, saving = false) }; refresh() }
    fun openEntity(id: String) {
        val expected = ++route
        action {
            val e = io { core().entity(id) }
            if (route != expected || e.worldId != state.value.worldId) return@action
            val author = state.value.authorMode
            val types = io { core().relationTypes(e.worldId) }; val assets = io { core().assets(id) }
            val relations = io { core().relations(id, "", author, "") }; val links = io { core().backlinks(id, author, "") }
            val revisions = io { core().entityRevisions(id, -1) }; val event = if (e.kind == "event") io { core().worldEvent(id) } else null
            if (route == expected) mutable.update { it.copy(entity = e, types = types, assets = assets, relations = relations, relationFilter = "", moreRelations = relations.size == 50, backlinks = links, moreBacklinks = links.size == 50, revisions = revisions, moreRevisions = revisions.size == 50, event = event) }
        }
    }
    fun reloadDetails() { state.value.entity?.let { openEntity(it.id) } }
    fun save(entity: WorldEntity, accepted: (WorldEntity) -> Unit) = action {
        if (state.value.saving) return@action
        mutable.update { it.copy(saving = true) }
        try { val saved = io { core().saveEntity(entity) }; if (state.value.entity?.id == saved.id) { accepted(saved); openEntity(saved.id); refresh() } }
        finally { if (state.value.entity?.id == entity.id) mutable.update { it.copy(saving = false) } }
    }
    fun trash(entity: WorldEntity, value: Boolean) = action {
        io { core().trashEntity(entity.id, entity.revision, value) }
        if (state.value.entity?.id == entity.id) closeEntity() else refresh()
    }
    fun restoreRevision(revision: Long) = action {
        val e = state.value.entity ?: return@action
        io { core().restoreEntityRevision(e.id, e.revision, revision) }; if (state.value.entity?.id == e.id) openEntity(e.id)
    }
    fun relations(filter: String = state.value.relationFilter, more: Boolean = false) = action {
        val before = state.value; val e = before.entity ?: return@action
        val rows = io { core().relations(e.id, filter, before.authorMode, if (more) before.relations.lastOrNull()?.id ?: "" else "") }
        if (state.value.entity?.id == e.id) mutable.update { it.copy(relationFilter = filter, relations = if (more) (it.relations + rows).distinctBy { r -> r.id } else rows, moreRelations = rows.size == 50) }
    }
    fun moreBacklinks() = action {
        val before = state.value; val e = before.entity ?: return@action
        val rows = io { core().backlinks(e.id, before.authorMode, before.backlinks.lastOrNull()?.id ?: "") }
        if (state.value.entity?.id == e.id) mutable.update { it.copy(backlinks = (it.backlinks + rows).distinctBy { r -> r.id }, moreBacklinks = rows.size == 50) }
    }
    fun moreRevisions() = action {
        val before = state.value; val e = before.entity ?: return@action
        val rows = io { core().entityRevisions(e.id, before.revisions.lastOrNull()?.revision ?: -1) }
        if (state.value.entity?.id == e.id) mutable.update { it.copy(revisions = (it.revisions + rows).distinctBy { r -> r.revision }, moreRevisions = rows.size == 50) }
    }
    fun addType(label: String, inverse: String, directed: Boolean) = action {
        io { core().createRelationType(state.value.worldId, UnicodeText.requireValid(label), UnicodeText.requireValid(inverse), directed) }; reloadDetails()
    }
    fun addRelation(to: String, type: String, source: String, note: String) = action {
        val from = state.value.entity?.id ?: return@action
        io { core().createRelation(from, to, type, source, UnicodeText.requireValid(note)) }; if (state.value.entity?.id == from) reloadDetails()
    }
    fun removeRelation(id: String) = action { io { core().removeRelation(id) }; reloadDetails() }
    fun saveEvent(event: EventItem) = action {
        val entity = state.value.entity ?: return@action
        io { core().saveWorldEvent(event, entity.revision) }; if (state.value.entity?.id == entity.id) { reloadDetails(); refresh() }
    }
    fun rebuild() = action { val count = io { core().rebuildSearch() }; mutable.update { it.copy(info = "已重建 $count 条索引，正文与附件保留") }; refresh() }
    suspend fun choices(query: String, after: String = ""): List<WorldEntity> {
        val before = state.value
        return io { core().worldSearch(before.worldId, UnicodeText.requireValid(query), "name", before.authorMode, after) }
    }
    suspend fun referenceName(id: String): String {
        if (id.isEmpty()) return "未选择"
        val author = state.value.authorMode
        return io { val e = core().entity(id); if (!author && (e.authorSecret || e.canonStatus != "approved" || e.trashed)) "隐藏资料" else e.title }
    }
}
