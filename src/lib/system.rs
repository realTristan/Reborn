use serde_json::{Value, json};

pub struct System {
    sys: sysinfo::System,
}

impl System {
    pub fn new() -> Result<Self, String> {
        let sys = sysinfo::System::new().map_err(|e| e.to_string())?;
        let mut system = Self { sys };

        // The cpu usage is measured from the last refresh, so refresh once now
        system.refresh();
        return Ok(system);
    }

    // Update only the information that's used below
    fn refresh(&mut self) {
        self.sys.refresh_memory();
        self.sys
            .refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    }

    // Get the system information and return it as a json object
    pub fn info(&mut self) -> Value {
        self.refresh();
        return json!({
            "hardware_info": self.hardware_info(),
            "processes": self.processes()
        });
    }

    // Get the names of the processes from the last time that info() was called
    pub fn process_names(&self) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();

        for process in self.sys.processes().values() {
            names.push(process.name().to_string_lossy().to_string());
        }
        return names;
    }

    // Get the hardware information
    fn hardware_info(&self) -> Value {
        return json!({
            "total_memory": self.sys.total_memory().to_string(),
            "used_memory": self.sys.used_memory().to_string(),
            "total_swap": self.sys.total_swap().to_string(),
            "used_swap": self.sys.used_swap().to_string(),
            "boot_time": text_or_unknown(sysinfo::System::boot_time()),
            "up_time": text_or_unknown(sysinfo::System::uptime()),
            "system_name": text_or_unknown(sysinfo::System::name()),
            "system_os_version": text_or_unknown(sysinfo::System::long_os_version()),
            "system_host_name": text_or_unknown(sysinfo::System::host_name()),
            "distribution_id": sysinfo::System::distribution_id(),
            "available_memory": self.sys.available_memory().to_string(),
            "number_of_cpus": sysinfo::System::physical_core_count().ok()
        });
    }

    // Get the processes
    fn processes(&self) -> Vec<Value> {
        let mut processes: Vec<Value> = Vec::new();

        for (pid, process) in self.sys.processes() {
            processes.push(process_info(pid, process));
        }
        return processes;
    }
}

// Get the information of a single process
fn process_info(pid: &sysinfo::Pid, process: &sysinfo::Process) -> Value {
    return json!({
        "pid": pid.to_string(),
        "name": process.name().to_string_lossy(),
        "memory_usage": process.memory().to_string(),
        "virtual_memory": process.virtual_memory().to_string(),
        "cpu_usage": process.cpu_usage().to_string(),
        "start_time": process.start_time().to_string(),
        "run_time": process.run_time().to_string()
    });
}

// Some of the values aren't available on every computer
fn text_or_unknown<T: ToString, E>(value: Result<T, E>) -> String {
    return match value {
        Ok(value) => value.to_string(),
        Err(_) => String::from("Unknown"),
    };
}

#[cfg(test)]
mod tests {
    use super::System;

    #[test]
    fn info() {
        let mut system = System::new().unwrap();
        let info = system.info();
        let hardware_info = info["hardware_info"].as_object().unwrap();
        assert_eq!(hardware_info.len(), 12);

        let own_pid = std::process::id().to_string();
        let processes = info["processes"].as_array().unwrap();
        assert!(
            processes
                .iter()
                .any(|process| process["pid"] == own_pid.as_str())
        );
    }
}
