#![forbid(unsafe_code)]

/// Dispatch only an approved request by the local primary bot outside manual control.
pub fn may_dispatch(primary: bool, approved: bool, local: bool, manual: bool) -> bool {
    primary & approved & local & !manual
}

/// Bind one click to the same proposal, panel and model with no concurrent turn.
pub fn may_approve(same_request: bool, same_panel: bool, same_model: bool, busy: bool) -> bool {
    same_request & same_panel & same_model & !busy
}

/// Never delegate a scheduled turn, a self-message or a cross-provider request.
pub fn may_delegate(scheduled: bool, same_bot: bool, hosted: bool, peer_hosted: bool) -> bool {
    !scheduled & !same_bot & (hosted == peer_hosted)
}

/// Background work cannot switch inference providers or gain search access.
pub fn may_run_task(was_hosted: bool, hosted: bool, had_search: bool, search: bool) -> bool {
    (was_hosted == hosted) & (had_search | !search)
}

/// Position is scoped to a single interactive search in the consenting chat.
pub fn may_share_position(scheduled: bool, search: bool, same_bot: bool, same_chat: bool) -> bool {
    !scheduled & search & same_bot & same_chat
}

/// An unsent message or image can reappear only at its original destination.
pub fn may_restore_draft(
    same_bot: bool,
    same_chat: bool,
    same_provider: bool,
    same_search: bool,
) -> bool {
    same_bot & same_chat & same_provider & same_search
}
