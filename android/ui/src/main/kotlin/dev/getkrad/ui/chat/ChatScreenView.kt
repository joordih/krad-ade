package dev.getkrad.ui.chat

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.livedata.observeAsState
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshots.Snapshot
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import dev.getkrad.presentation.chat.ChatScreen
import dev.getkrad.presentation.chat.ChatViewModel
import dev.getkrad.presentation.chat.MessageView
import dev.getkrad.ui.R
import dev.getkrad.ui.components.Button
import dev.getkrad.ui.components.ChatLine
import dev.getkrad.ui.components.Empty
import dev.getkrad.ui.components.Heading
import dev.getkrad.ui.components.Label
import dev.getkrad.ui.components.Notice
import dev.getkrad.ui.components.Panel
import dev.getkrad.ui.components.RequestLine
import dev.getkrad.ui.components.Spinner
import dev.getkrad.ui.theme.Krad
import dev.getkrad.ui.theme.Size
import dev.getkrad.ui.theme.Type
import kotlinx.coroutines.launch

private const val NEAR_END = 48

@Composable
internal fun ChatScreenView(model: ChatViewModel, modifier: Modifier = Modifier) {
    val screen by model.state().observeAsState()
    val draft by model.draft().observeAsState("")
    val chat = screen?.takeIf { it.isOpen } ?: return
    Column(modifier.fillMaxSize(), horizontalAlignment = Alignment.CenterHorizontally) {
        Box(Modifier.weight(1f).widthIn(max = Size.reading).fillMaxWidth()) { Conversation(chat, model) }
        Column(
            Modifier.widthIn(max = Size.reading).padding(start = Size.small, end = Size.small, bottom = Size.small),
            Arrangement.spacedBy(Size.small),
        ) {
            chat.notice?.let { Notice(it, onDismiss = model::dismissNotice) }
            val composer = chat.composer
            Composer(
                draft, model::type, if (composer.working) "Queue a message" else "Message ${composer.options.name}",
                composer.options, OptionActions(model::chooseModel, model::chooseEffort, model::chooseMode),
                composer.canSend, composer.canSteer, composer.sending, model::send, blocked = composer.blocked,
                onInterrupt = if (composer.working) model::interrupt else null,
            )
        }
    }
}

@Composable
private fun Conversation(chat: ChatScreen, model: ChatViewModel) {
    val list = remember(chat.chat) { LazyListState() }
    val messages = remember(chat.messages) { chat.messages.asReversed() }
    val atEnd by remember(list) {
        derivedStateOf { list.firstVisibleItemIndex == 0 && list.firstVisibleItemScrollOffset < NEAR_END }
    }
    val latest = messages.firstOrNull()
    var seen by remember(list) { mutableStateOf<MessageView?>(null) }
    val stays = Snapshot.withoutReadObservation { atEnd }
    SideEffect {
        if (stays) {
            if (latest !== seen) list.requestScrollToItem(0)
            seen = latest
        }
    }
    Box(Modifier.fillMaxSize()) {
        if (messages.isEmpty() && chat.requests.isEmpty()) Blank(chat)
        LazyColumn(
            Modifier.fillMaxSize(), list, PaddingValues(Size.large), reverseLayout = true,
            verticalArrangement = Arrangement.spacedBy(Size.wide, Alignment.Bottom),
        ) {
            item(key = "end") { Footer(chat, model) }
            items(messages, key = { it.key }) { MessageItem(it) }
            if (chat.hasEarlier) {
                item(key = "earlier") {
                    Button(
                        if (chat.loadingEarlier) "Loading…" else "Show earlier messages", model::loadEarlier,
                        enabled = !chat.loadingEarlier,
                    )
                }
            }
        }
        if (!atEnd) JumpToEnd(latest !== seen, list, Modifier.align(Alignment.BottomCenter))
    }
}

@Composable
private fun JumpToEnd(isNew: Boolean, list: LazyListState, modifier: Modifier) {
    val scope = rememberCoroutineScope()
    Button(
        if (isNew) "New content" else "Latest", { scope.launch { list.scrollToItem(0) } },
        modifier.padding(Size.small), icon = R.drawable.ic_arrow_down_01,
    )
}

@Composable
private fun Blank(chat: ChatScreen) {
    Box(Modifier.fillMaxSize(), Alignment.Center) {
        if (chat.loading || chat.link.isBusy) {
            Spinner(size = Size.wide)
        } else {
            Empty(R.drawable.ic_bubble_chat, "Nothing here yet", "Send a message to put this agent to work.")
        }
    }
}

@Composable
private fun Footer(chat: ChatScreen, model: ChatViewModel) {
    Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(Size.small)) {
        chat.requests.forEach { request ->
            Panel { RequestLine(request, { model.open(request) }) }
        }
        chat.notices.forEach { Notice(it) }
        if (chat.queued.isNotEmpty()) {
            Heading("Queued")
            chat.queued.forEach { Label(it, style = Type.small, color = Krad.colors.subtle, lines = 2) }
        }
        if (chat.team.isNotEmpty()) {
            Heading("Agents in this session")
            chat.team.forEach { ChatLine(it, { model.open(it.chat) }) }
        }
        if (chat.composer.context.isNotEmpty()) {
            Label(chat.composer.context, style = Type.small, color = Krad.colors.muted)
        }
    }
}
