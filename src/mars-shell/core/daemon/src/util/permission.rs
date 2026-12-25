use std::collections::HashMap;
use std::time::Duration;

use zbus::Connection;
use zbus::zvariant::Value;

use super::bus_call;
use super::bus_call::Call;
use super::bus_call::CallError;
use super::bus_call::Target;

const SERVICE: &str = "org.freedesktop.PolicyKit1";
const AUTHORITY: Target<'static> = Target {
    service: SERVICE,
    path: "/org/freedesktop/PolicyKit1/Authority",
    interface: "org.freedesktop.PolicyKit1.Authority",
};
const MAY_ASK_PASSWORD: u32 = 1;
const CANCELLED_WITHIN: Duration = Duration::from_secs(5);

type Verdict = (bool, bool, HashMap<String, String>);

pub async fn granted(
    connection: &Connection,
    action: &str,
    within: Duration,
) -> Result<(), CallError> {
    let own_name = connection
        .unique_name()
        .map(|name| name.as_str())
        .unwrap_or_default();
    let ourselves = (
        "system-bus-name",
        HashMap::from([("name", Value::from(own_name))]),
    );
    let details: HashMap<&str, &str> = HashMap::new();
    let cancellation_id = action;
    let body = (
        ourselves,
        action,
        details,
        MAY_ASK_PASSWORD,
        cancellation_id,
    );
    let call = Call::may_ask_password("CheckAuthorization", within);
    match bus_call::answered(connection, &AUTHORITY, &call, &body).await {
        Ok((true, _, _)) => Ok(()),
        Ok::<Verdict, _>(_) => Err(CallError::NotPermitted),
        Err(CallError::TimedOut(_)) => {
            if let Err(error) = take_prompt_away(connection, cancellation_id).await {
                log::warn!("permission: closing the unanswered prompt for {action}: {error}");
            }
            Err(CallError::PasswordNotEntered)
        }
        Err(error) => Err(error),
    }
}

async fn take_prompt_away(connection: &Connection, cancellation_id: &str) -> Result<(), CallError> {
    bus_call::call(
        connection,
        &AUTHORITY,
        "CancelCheckAuthorization",
        &(cancellation_id,),
        CANCELLED_WITHIN,
    )
    .await
}
