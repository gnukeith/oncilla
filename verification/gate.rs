/// Only the primary bot may access the remote computer, on an explicit user request.
pub fn may_inspect(primary: bool, requested: bool) -> bool {
    primary & requested
}
