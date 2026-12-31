use super::finding::{Finding, Severity};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ProgramKind {
    // Only used for clicking or replaying input
    AutoClicker,
    // Used for a lot of other things too, such as shortcuts
    Automation,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MacroProgram {
    pub name: &'static str,
    pub kind: ProgramKind,
}

// The process names in lowercase without .exe, and the name of the program. The
// whole name has to be the same. The software of mouse and keyboard brands isn't in
// here, because almost everyone with a gaming mouse has it running.
const AUTO_CLICKERS: [(&str, &str); 12] = [
    ("autoclicker", "Auto Clicker"),
    ("autoclicker-3.0", "Auto Clicker"),
    ("opautoclicker", "OP Auto Clicker"),
    ("gs auto clicker", "GS Auto Clicker"),
    ("gsautoclicker", "GS Auto Clicker"),
    ("speedautoclicker", "Speed Auto Clicker"),
    ("fastautoclicker", "Fast Auto Clicker"),
    ("free auto clicker", "Free Auto Clicker"),
    ("tinytask", "TinyTask"),
    ("macrorecorder", "Macro Recorder"),
    ("mini mouse macro", "Mini Mouse Macro"),
    ("minimousemacro", "Mini Mouse Macro"),
];

const AUTOMATION: [(&str, &str); 6] = [
    ("autohotkey", "AutoHotkey"),
    ("autohotkey32", "AutoHotkey"),
    ("autohotkey64", "AutoHotkey"),
    ("autohotkeyu64", "AutoHotkey"),
    ("autoit3", "AutoIt"),
    ("macrocreator", "Macro Creator"),
];

impl MacroProgram {
    pub fn to_finding(self) -> Finding {
        let name: &str = self.name;
        let code: String = format!("program_{name}");

        return match self.kind {
            ProgramKind::AutoClicker => Finding::new(
                &code,
                Severity::Suspicious,
                format!("{name} is running, which clicks automatically"),
            ),
            ProgramKind::Automation => Finding::new(
                &code,
                Severity::Info,
                format!(
                    "{name} is running. It can be used for macros, but also for normal shortcuts"
                ),
            ),
        };
    }
}

// Find the programs that are used for macros in the process list
pub fn find_macro_programs(processes: &[String]) -> Vec<MacroProgram> {
    let mut found: Vec<MacroProgram> = Vec::new();

    for process in processes {
        let Some(program) = find_program(process) else {
            continue;
        };

        if !found.contains(&program) {
            found.push(program);
        }
    }
    return found;
}

fn find_program(process: &str) -> Option<MacroProgram> {
    let process: String = process.to_lowercase();
    let process: &str = process.trim_end_matches(".exe");

    if let Some(name) = find_name(&AUTO_CLICKERS, process) {
        let kind = ProgramKind::AutoClicker;
        return Some(MacroProgram { name, kind });
    }

    let name: &str = find_name(&AUTOMATION, process)?;
    let kind = ProgramKind::Automation;
    return Some(MacroProgram { name, kind });
}

fn find_name(programs: &[(&str, &'static str)], process: &str) -> Option<&'static str> {
    for (process_name, name) in programs {
        if process == *process_name {
            return Some(name);
        }
    }
    return None;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find(processes: &[&str]) -> Vec<MacroProgram> {
        let processes: Vec<String> = processes.iter().map(|name| name.to_string()).collect();
        return find_macro_programs(&processes);
    }

    #[test]
    fn finds_programs_once() {
        let programs = find(&["OPAutoClicker.exe", "opautoclicker.exe", "AutoHotkey64.exe"]);
        assert_eq!(programs.len(), 2);
        assert_eq!(programs[0].to_finding().severity, Severity::Suspicious);
        assert_eq!(programs[1].to_finding().severity, Severity::Info);
    }

    #[test]
    fn ignores_normal_programs() {
        let programs = find(&[
            "explorer.exe",
            "lghub.exe",
            "Razer Synapse 3.exe",
            "steam.exe",
            "my autoclicker notes.exe",
        ]);
        assert_eq!(programs, []);
    }
}
