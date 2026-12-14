//! Pipeline, redirection, chaining, and command execution engine.

use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::process::{Command, Stdio};
use std::time::Instant;

use crate::builtins::{
    expand_user_path, is_builtin, is_cmd_internal, is_powershell_cmdlet, run_builtin,
    which_executable, ExecContext,
};
use crate::config::SokhoConfig;
use crate::parser::{build_pipeline, parse_chain_stages, CommandCall, Pipeline, Redirect};

enum ResolvedCmd {
    Exec(Vec<String>),
    PowerShell(String),
}

fn resolve_external(cmd: &str, env: &BTreeMap<String, String>) -> Option<ResolvedCmd> {
    let expanded = expand_user_path(cmd);
    if expanded
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("ps1"))
        && expanded.is_file()
    {
        return Some(ResolvedCmd::Exec(vec![
            "powershell.exe".into(),
            "-NoLogo".into(),
            "-NoProfile".into(),
            "-ExecutionPolicy".into(),
            "Bypass".into(),
            "-File".into(),
            expanded.to_string_lossy().to_string(),
        ]));
    }

    let path_env = env.get("PATH").map(String::as_str).unwrap_or("");
    if let Some(found) = which_executable(cmd, path_env) {
        if found.extension().is_some_and(|e| e.eq_ignore_ascii_case("ps1")) {
            return Some(ResolvedCmd::Exec(vec![
                "powershell.exe".into(),
                "-NoLogo".into(),
                "-NoProfile".into(),
                "-ExecutionPolicy".into(),
                "Bypass".into(),
                "-File".into(),
                found.to_string_lossy().to_string(),
            ]));
        }
        return Some(ResolvedCmd::Exec(vec![found.to_string_lossy().to_string()]));
    }

    if is_powershell_cmdlet(cmd) {
        return Some(ResolvedCmd::PowerShell(cmd.to_string()));
    }
    if is_cmd_internal(cmd) {
        return Some(ResolvedCmd::Exec(vec!["cmd.exe".into(), "/c".into(), cmd.to_string()]));
    }
    None
}

fn quote_ps_arg(arg: &str) -> String {
    if arg.is_empty() || arg.chars().any(|c| c.is_whitespace() || matches!(c, '"' | '\'' | '$' | '`')) {
        format!("'{}'", arg.replace('\'', "''"))
    } else {
        arg.to_string()
    }
}

fn build_command(resolved: ResolvedCmd, args: &[String], env: &BTreeMap<String, String>) -> Command {
    let mut c = match resolved {
        ResolvedCmd::Exec(prefix) => {
            let mut cmd = Command::new(&prefix[0]);
            if prefix.len() > 1 {
                cmd.args(&prefix[1..]);
            }
            cmd.args(args);
            cmd
        }
        ResolvedCmd::PowerShell(cmdlet) => {
            let mut ps_parts = vec![cmdlet];
            ps_parts.extend(args.iter().map(|a| quote_ps_arg(a)));
            let line = ps_parts.join(" ");
            let mut cmd = Command::new("powershell.exe");
            cmd.args(["-NoLogo", "-NoProfile", "-Command", &line]);
            cmd
        }
    };
    c.env_clear();
    c.envs(env.iter());
    c
}

fn read_input_redirects(redirects: &[Redirect], config: &SokhoConfig) -> Result<Option<String>, ()> {
    let mut latest = None;
    for r in redirects {
        if r.mode == "<" {
            let path = expand_user_path(&r.target);
            match fs::read_to_string(&path) {
                Ok(text) => latest = Some(text),
                Err(err) => {
                    let msg = config.palette().red.paint(&format!("sokho: cannot open '{}': {}", path.display(), err));
                    eprintln!("{}", msg);
                    return Err(());
                }
            }
        }
    }
    Ok(latest)
}

fn apply_redirects(
    redirects: &[Redirect],
    mut stdout_text: String,
    mut stderr_text: String,
    config: &SokhoConfig,
) -> Result<(Option<String>, Option<String>), ()> {
    if redirects.iter().any(|r| r.mode == "2>&1") && !stderr_text.is_empty() {
        stdout_text.push_str(&stderr_text);
        stderr_text.clear();
    }

    let mut out_rem = Some(stdout_text);
    let mut err_rem = Some(stderr_text);

    for r in redirects {
        if matches!(r.mode.as_str(), "2>&1" | "<") {
            continue;
        }
        let path = expand_user_path(&r.target);
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                let _ = fs::create_dir_all(parent);
            }
        }
        let append = matches!(r.mode.as_str(), ">>" | "2>>");
        let is_err = matches!(r.mode.as_str(), "2>" | "2>>");
        let content = if is_err {
            err_rem.as_deref().unwrap_or("")
        } else {
            out_rem.as_deref().unwrap_or("")
        };

        let mut opts = OpenOptions::new();
        opts.create(true).write(true);
        if append {
            opts.append(true);
        } else {
            opts.truncate(true);
        }
        match opts.open(&path).and_then(|mut f| f.write_all(content.as_bytes())) {
            Ok(()) => {
                if is_err {
                    err_rem = None;
                } else {
                    out_rem = None;
                }
            }
            Err(err) => {
                let msg = config
                    .palette()
                    .red
                    .paint(&format!("sokho: redirection failed for '{}': {}", path.display(), err));
                eprintln!("{}", msg);
                return Err(());
            }
        }
    }

    Ok((out_rem, err_rem))
}

pub struct ShellExecutor {
    pub config: SokhoConfig,
    pub env: BTreeMap<String, String>,
    pub last_exit: i32,
    pub last_duration_ms: u128,
    pub should_exit: bool,
    pub exit_code: i32,
    pub capture_output: Option<String>,
    pub capture_error: Option<String>,
}

impl ShellExecutor {
    pub fn new(config: SokhoConfig) -> Self {
        let env: BTreeMap<String, String> = std::env::vars().collect();
        Self {
            config,
            env,
            last_exit: 0,
            last_duration_ms: 0,
            should_exit: false,
            exit_code: 0,
            capture_output: None,
            capture_error: None,
        }
    }

    fn emit_stdout(&mut self, text: &str) {
        if let Some(buf) = self.capture_output.as_mut() {
            buf.push_str(text);
        } else {
            let mut out = io::stdout().lock();
            let _ = out.write_all(text.as_bytes());
            let _ = out.flush();
        }
    }

    fn emit_stderr(&mut self, text: &str) {
        if let Some(buf) = self.capture_error.as_mut() {
            buf.push_str(text);
        } else {
            let mut err = io::stderr().lock();
            let _ = err.write_all(text.as_bytes());
            let _ = err.flush();
        }
    }

    pub fn execute_line(&mut self, line: &str) -> i32 {
        let stripped = line.trim();
        if stripped.is_empty() {
            return self.last_exit;
        }

        let t0 = Instant::now();
        let stages = match parse_chain_stages(stripped) {
            Ok(s) => s,
            Err(err) => {
                let msg = self.config.palette().red.paint(&format!("syntax error: {}\n", err));
                self.emit_stderr(&msg);
                self.last_exit = 2;
                self.last_duration_ms = t0.elapsed().as_millis();
                return 2;
            }
        };

        // Pre-validate all stages syntactically before mutating shell state.
        for stage in &stages {
            if let Err(err) = build_pipeline(&stage.spans, &self.env, &self.config.aliases, self.last_exit) {
                let msg = self.config.palette().red.paint(&format!("syntax error: {}\n", err));
                self.emit_stderr(&msg);
                self.last_exit = 2;
                self.last_duration_ms = t0.elapsed().as_millis();
                return 2;
            }
        }

        for stage in stages {
            if stage.op.as_deref() == Some("&&") && self.last_exit != 0 {
                continue;
            }
            if stage.op.as_deref() == Some("||") && self.last_exit == 0 {
                continue;
            }

            let pipeline = match build_pipeline(&stage.spans, &self.env, &self.config.aliases, self.last_exit) {
                Ok(p) => p,
                Err(err) => {
                    let msg = self.config.palette().red.paint(&format!("syntax error: {}\n", err));
                    self.emit_stderr(&msg);
                    self.last_exit = 2;
                    break;
                }
            };

            let code = if pipeline.commands.len() == 1
                && pipeline.commands[0].redirects.is_empty()
                && self.capture_output.is_none()
            {
                self.run_single_unredirected(&pipeline.commands[0])
            } else {
                self.run_pipeline_buffered(&pipeline)
            };

            self.last_exit = code;
            if self.should_exit {
                break;
            }
        }

        self.last_duration_ms = t0.elapsed().as_millis();
        self.last_exit
    }

    fn run_single_unredirected(&mut self, call: &CommandCall) -> i32 {
        let cmd = &call.argv[0];
        let args = &call.argv[1..];

        if is_builtin(cmd) {
            let mut ctx = ExecContext {
                config: &mut self.config,
                env: &mut self.env,
                stdin_text: "",
                is_piped: false,
                out_buf: String::new(),
                err_buf: String::new(),
                should_exit: false,
                exit_code: 0,
            };
            let code = run_builtin(&mut ctx, cmd, args);
            if ctx.should_exit {
                self.should_exit = true;
                self.exit_code = ctx.exit_code;
            }
            return code;
        }

        let Some(resolved) = resolve_external(cmd, &self.env) else {
            if call.argv.len() == 1 {
                let candidate = expand_user_path(cmd);
                if candidate.is_dir() {
                    let mut ctx = ExecContext {
                        config: &mut self.config,
                        env: &mut self.env,
                        stdin_text: "",
                        is_piped: false,
                        out_buf: String::new(),
                        err_buf: String::new(),
                        should_exit: false,
                        exit_code: 0,
                    };
                    return run_builtin(&mut ctx, "cd", std::slice::from_ref(cmd));
                }
            }
            let msg = self.config.palette().red.paint(&format!("sokho: command not found: '{}'\n", cmd));
            self.emit_stderr(&msg);
            return 127;
        };

        let mut command = build_command(resolved, args, &self.env);
        match command
            .stdin(Stdio::inherit())
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .status()
        {
            Ok(status) => status.code().unwrap_or(130),
            Err(err) => {
                let msg = self
                    .config
                    .palette()
                    .red
                    .paint(&format!("sokho: failed to start '{}': {}\n", cmd, err));
                self.emit_stderr(&msg);
                126
            }
        }
    }

    fn run_pipeline_buffered(&mut self, pipeline: &Pipeline) -> i32 {
        let mut stdin_data = String::new();
        let mut last_code = 0i32;

        for (idx, call) in pipeline.commands.iter().enumerate() {
            let is_last = idx + 1 == pipeline.commands.len();
            let has_redirs = !call.redirects.is_empty();
            let capture_stage = (!is_last) || has_redirs || self.capture_output.is_some();

            if let Ok(Some(input_override)) = read_input_redirects(&call.redirects, &self.config) {
                stdin_data = input_override;
            } else if read_input_redirects(&call.redirects, &self.config).is_err() {
                return 1;
            }

            let cmd = &call.argv[0];
            let args = &call.argv[1..];
            let (mut stdout_text, mut stderr_text): (String, String);

            if is_builtin(cmd) {
                let mut ctx = ExecContext {
                    config: &mut self.config,
                    env: &mut self.env,
                    stdin_text: &stdin_data,
                    is_piped: capture_stage,
                    out_buf: String::new(),
                    err_buf: String::new(),
                    should_exit: false,
                    exit_code: 0,
                };
                last_code = run_builtin(&mut ctx, cmd, args);
                if ctx.should_exit {
                    self.should_exit = true;
                    self.exit_code = ctx.exit_code;
                }
                stdout_text = ctx.out_buf;
                stderr_text = ctx.err_buf;
            } else {
                let Some(resolved) = resolve_external(cmd, &self.env) else {
                    let msg = self.config.palette().red.paint(&format!("sokho: command not found: '{}'\n", cmd));
                    self.emit_stderr(&msg);
                    return 127;
                };
                let mut command = build_command(resolved, args, &self.env);
                let has_stdin = idx > 0 || call.redirects.iter().any(|r| r.mode == "<");
                if has_stdin {
                    command.stdin(Stdio::piped());
                } else {
                    command.stdin(Stdio::inherit());
                }
                if capture_stage {
                    command.stdout(Stdio::piped()).stderr(Stdio::piped());
                } else {
                    command.stdout(Stdio::inherit()).stderr(Stdio::inherit());
                }

                match command.spawn() {
                    Ok(mut child) => {
                        if has_stdin {
                            if let Some(mut child_in) = child.stdin.take() {
                                let payload = stdin_data.as_bytes().to_vec();
                                std::thread::spawn(move || {
                                    let _ = child_in.write_all(&payload);
                                });
                            }
                        }
                        match child.wait_with_output() {
                            Ok(output) => {
                                last_code = output.status.code().unwrap_or(130);
                                stdout_text = String::from_utf8_lossy(&output.stdout).to_string();
                                stderr_text = String::from_utf8_lossy(&output.stderr).to_string();
                            }
                            Err(err) => {
                                let msg = self.config.palette().red.paint(&format!("sokho: {}: {}\n", cmd, err));
                                self.emit_stderr(&msg);
                                return 126;
                            }
                        }
                    }
                    Err(err) => {
                        let msg = self
                            .config
                            .palette()
                            .red
                            .paint(&format!("sokho: failed to start '{}': {}\n", cmd, err));
                        self.emit_stderr(&msg);
                        return 126;
                    }
                }
            }

            if has_redirs {
                let Ok((out_rem, err_rem)) = apply_redirects(&call.redirects, stdout_text, stderr_text, &self.config) else {
                    return 1;
                };
                stdout_text = out_rem.unwrap_or_default();
                stderr_text = err_rem.unwrap_or_default();
            }

            if !stderr_text.is_empty() {
                self.emit_stderr(&stderr_text);
            }

            if !is_last {
                stdin_data = stdout_text;
            } else if capture_stage && !stdout_text.is_empty() {
                self.emit_stdout(&stdout_text);
            }
        }

        last_code
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    fn make_test_exec(tmp: &Path) -> ShellExecutor {
        let cfg = SokhoConfig::load(Some(tmp.join(".sokho")));
        let mut ex = ShellExecutor::new(cfg);
        ex.capture_output = Some(String::new());
        ex.capture_error = Some(String::new());
        ex
    }

    #[test]
    fn pipeline_redirection_and_chaining_work() {
        let _guard = crate::builtins::CWD_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let tmp = std::env::temp_dir().join(format!("sokho_exec_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let old_cwd = std::env::current_dir().unwrap();
        let work = tmp.join("work");
        fs::create_dir_all(&work).unwrap();
        std::env::set_current_dir(&work).unwrap();

        let mut ex = make_test_exec(&tmp);
        fs::write(work.join("app.rs"), "fn main() {}\n").unwrap();
        fs::write(work.join("notes.md"), "# doc\n").unwrap();

        assert_eq!(ex.execute_line("ls | grep .rs > out.txt"), 0);
        assert_eq!(fs::read_to_string(work.join("out.txt")).unwrap().trim(), "app.rs");

        assert_eq!(ex.execute_line("export SOKHO_X=hello && echo $SOKHO_X"), 0);
        assert!(ex.capture_output.as_deref().unwrap().contains("hello"));

        assert_eq!(ex.execute_line("echo first > log.txt && grep missing log.txt || echo fallback >> log.txt"), 0);
        let lines: Vec<String> = fs::read_to_string(work.join("log.txt")).unwrap().lines().map(String::from).collect();
        assert_eq!(lines, vec!["first", "fallback"]);

        assert_eq!(ex.execute_line("exit 5"), 5);
        assert!(ex.should_exit);
        assert_eq!(ex.exit_code, 5);

        std::env::set_current_dir(old_cwd).unwrap();
        let _ = fs::remove_dir_all(&tmp);
    }
}
