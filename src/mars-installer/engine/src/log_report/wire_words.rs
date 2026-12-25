use mars_install_proto::Check;
use mars_install_proto::ErrorCode;
use mars_install_proto::FailureReason;
use mars_install_proto::Phase;
use mars_install_proto::Step;
use serde::de::DeserializeOwned;

pub(super) fn is_wire_word(token: &str) -> bool {
    names::<Step>(token)
        || names::<Phase>(token)
        || names::<ErrorCode>(token)
        || names::<FailureReason>(token)
        || names::<Check>(token)
}

fn names<T: DeserializeOwned>(token: &str) -> bool {
    serde_json::from_value::<T>(serde_json::Value::String(token.to_owned())).is_ok()
}
