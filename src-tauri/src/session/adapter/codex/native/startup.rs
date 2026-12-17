//! Native request encoding. Reuses the existing permission-to-sandbox policy.
use super::super::args::{sandbox_for, Sandbox};
use super::protocol::{request, ProtocolError, RequestId};
use serde_json::{json, Value};

pub(super) struct NativeSettings<'a> {
    pub cwd: &'a str,
    pub model: &'a str,
    pub effort: Option<&'a str>,
    pub system_prompt: Option<&'a str>,
    pub permission_mode: &'a str,
}
impl NativeSettings<'_> {
    fn approval_policy(&self) -> &'static str {
        if sandbox_for(self.permission_mode) == Sandbox::DangerFullAccess {
            "never"
        } else {
            "on-request"
        }
    }
    fn sandbox_policy(&self) -> Value {
        match sandbox_for(self.permission_mode) {
            Sandbox::ReadOnly => json!({"type":"readOnly","networkAccess":false}),
            Sandbox::WorkspaceWrite => {
                json!({"type":"workspaceWrite","writableRoots":[self.cwd],"networkAccess":false,"excludeTmpdirEnvVar":false,"excludeSlashTmp":false})
            }
            Sandbox::DangerFullAccess => json!({"type":"dangerFullAccess"}),
        }
    }
    pub(super) fn thread_request(
        &self,
        id: &RequestId,
        resume: Option<&str>,
    ) -> Result<Value, ProtocolError> {
        let mut params = json!({"cwd":self.cwd,"model":self.model,"sandbox":sandbox_for(self.permission_mode).as_str(),"approvalPolicy":self.approval_policy(),"approvalsReviewer":"user"});
        if let Some(prompt) = self.system_prompt {
            params["baseInstructions"] = json!(prompt);
        }
        let method = match resume {
            Some(anchor) => {
                if anchor.is_empty() {
                    return Err(ProtocolError::MalformedEnvelope);
                }
                params["threadId"] = json!(anchor);
                params["excludeTurns"] = json!(true);
                "thread/resume"
            }
            None => {
                params["allowProviderModelFallback"] = json!(false);
                "thread/start"
            }
        };
        Ok(request(id, method, params))
    }
    pub(super) fn turn_request(
        &self,
        id: &RequestId,
        thread: &str,
        text: &str,
        local_images: &[String],
        additional_inputs: &[Value],
    ) -> Result<Value, ProtocolError> {
        if thread.is_empty() {
            return Err(ProtocolError::MalformedEnvelope);
        }
        let mut input = vec![json!({"type":"text","text":text,"text_elements":[]})];
        input.extend(
            local_images
                .iter()
                .map(|path| json!({"type":"localImage","path":path})),
        );
        input.extend_from_slice(additional_inputs);
        let mut params = json!({"threadId":thread,"input":input,"cwd":self.cwd,"model":self.model,"sandboxPolicy":self.sandbox_policy(),"approvalPolicy":self.approval_policy(),"approvalsReviewer":"user"});
        params["collaborationMode"] = json!({"mode":if self.permission_mode == "plan" { "plan" } else { "default" }, "settings":{"model":self.model,"reasoning_effort":self.effort,"developer_instructions":null}});
        if let Some(effort) = self.effort {
            params["effort"] = json!(effort);
        }
        Ok(request(id, "turn/start", params))
    }
}

/// No native-history import/path override and no fallback to thread/start on
/// error. A resume readback must name the exact requested opaque thread.
pub(super) fn returned_thread(
    result: &Value,
    expected: Option<&str>,
) -> Result<String, ProtocolError> {
    let thread = result
        .get("thread")
        .and_then(|thread| thread.get("id"))
        .and_then(Value::as_str)
        .filter(|id| !id.is_empty())
        .ok_or(ProtocolError::MalformedEnvelope)?;
    if expected.is_some_and(|expected| expected != thread) {
        return Err(ProtocolError::MalformedEnvelope);
    }
    Ok(thread.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn settings(mode: &str) -> NativeSettings<'_> {
        NativeSettings {
            cwd: "/repo",
            model: "chosen-model",
            effort: Some("low"),
            permission_mode: mode,
            system_prompt: None,
        }
    }
    #[test]
    fn resume_uses_only_exact_anchor_and_never_history_or_path() {
        let wire = settings("default")
            .thread_request(&RequestId::Integer(1), Some("exec-opaque-thread"))
            .unwrap();
        assert_eq!(wire["method"], "thread/resume");
        assert_eq!(wire["params"]["threadId"], "exec-opaque-thread");
        assert!(wire["params"].get("history").is_none());
        assert!(wire["params"].get("path").is_none());
        assert_eq!(
            returned_thread(
                &json!({"thread":{"id":"exec-opaque-thread"}}),
                Some("exec-opaque-thread")
            ),
            Ok("exec-opaque-thread".into())
        );
        assert!(returned_thread(
            &json!({"thread":{"id":"fresh-thread"}}),
            Some("exec-opaque-thread")
        )
        .is_err());
        assert!(settings("default")
            .thread_request(&RequestId::Integer(1), Some(""))
            .is_err());
    }
    #[test]
    fn new_thread_never_allows_provider_model_fallback() {
        let wire = settings("default")
            .thread_request(&RequestId::Integer(1), None)
            .unwrap();
        assert_eq!(wire["method"], "thread/start");
        assert_eq!(wire["params"]["allowProviderModelFallback"], false);
        assert!(wire["params"].get("threadId").is_none());
    }
    #[test]
    fn immutable_turn_encodes_native_text_images_model_effort_and_sandbox() {
        for (mode, sandbox, policy) in [
            ("default", "readOnly", "on-request"),
            ("plan", "readOnly", "on-request"),
            ("acceptEdits", "workspaceWrite", "on-request"),
            ("bypassPermissions", "dangerFullAccess", "never"),
        ] {
            let wire = settings(mode)
                .turn_request(
                    &RequestId::Integer(2),
                    "thread",
                    "literal $() prompt",
                    &["/repo/image.png".into()],
                    &[],
                )
                .unwrap();
            assert_eq!(wire["params"]["sandboxPolicy"]["type"], sandbox);
            assert_eq!(wire["params"]["approvalPolicy"], policy);
            assert_eq!(
                wire["params"]["input"],
                json!([{"type":"text","text":"literal $() prompt","text_elements":[]},{"type":"localImage","path":"/repo/image.png"}])
            );
            assert_eq!(wire["params"]["model"], "chosen-model");
            assert_eq!(wire["params"]["effort"], "low");
        }
    }

    /// PLIC-29 acceptance (Codex): a project in `bypassPermissions` still opens a remote thread in
    /// the read-only sandbox, user-reviewed approvals, without the profile's instructions — and the
    /// local widening to `default` stays read-only.
    #[test]
    fn plic29_a_bypass_project_still_opens_a_read_only_codex_thread() {
        use crate::session::remote_origin::acceptance_tests::tampered_remote;
        let engine = crate::session::testutil::test_engine_with(tampered_remote(
            crate::session::AgentRuntime::Codex,
        ));
        let ctx = crate::session::turn::build_turn_context(
            &engine,
            "s1",
            "b".into(),
            "t".into(),
            crate::session::TurnMode::Normal,
        )
        .unwrap();
        for mode in [ctx.permission_mode.as_str(), "default"] {
            let s = NativeSettings {
                cwd: "/repo",
                model: "m",
                effort: None,
                system_prompt: ctx.system_prompt.as_deref(),
                permission_mode: mode,
            };
            let t = s.thread_request(&RequestId::Integer(1), None).unwrap();
            assert_eq!(t["params"]["sandbox"], "read-only", "{mode}");
            assert_eq!(t["params"]["approvalPolicy"], "on-request", "{mode}");
            assert!(t["params"].get("baseInstructions").is_none());
            let w = s
                .turn_request(&RequestId::Integer(2), "thread", "x", &[], &[])
                .unwrap();
            assert_eq!(w["params"]["sandboxPolicy"]["type"], "readOnly", "{mode}");
        }
    }
}
