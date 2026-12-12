/// Dispatch only an approved request by the local primary bot outside manual control.
pub fn may_dispatch(primary: bool, approved: bool, local: bool, manual: bool) -> bool {
    primary & approved & local & !manual
}
