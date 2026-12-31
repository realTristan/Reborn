use serde_json::{json, Value};

pub struct System {
    sys: sysinfo::System
}

impl System {
    pub fn new() -> Result<Self, String> {
        // The cpu usage is measured from the last refresh, so refresh once now
        let mut system = Self { sys: sysinfo::System::new().map_err(|e| e.to_string())? };
        system.refresh();
        return Ok(system);
    }

    // Update only the information that's used below
    fn refresh(&mut self) {
        self.sys.refresh_memory();
        self.sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    }

    // Get the system information and return it as a json object
    pub fn info(&mut self) -> Value {
        self.refresh();
        return json!({
            "hardware_info": self.hardware_info(),
            "processes": self.processes()
        });
    }

    // Get the hardware information
    fn hardware_info(&self) -> Value {
        // Some of the values aren't available on every computer
        fn text<T: ToString, E>(value: Result<T, E>) -> String {
            return value.map_or(String::from("Unknown"), |value| value.to_string());
        }
        return json!({
            "total_memory": self.sys.total_memory().to_string(),
            "used_memory": self.sys.used_memory().to_string(),
            "total_swap": self.sys.total_swap().to_string(),
            "used_swap": self.sys.used_swap().to_string(),
            "boot_time": text(sysinfo::System::boot_time()),
            "up_time": text(sysinfo::System::uptime()),
            "system_name": text(sysinfo::System::name()),
            "system_os_version": text(sysinfo::System::long_os_version()),
            "system_host_name": text(sysinfo::System::host_name()),
            "distribution_id": sysinfo::System::distribution_id(),
            "available_memory": self.sys.available_memory().to_string(),
            "number_of_cpus": sysinfo::System::physical_core_count().ok()
        });
    }

    // Get the processes
    fn processes(&self) -> Vec<Value> {
        return self.sys.processes().iter().map(|(pid, process)| {
            json!({
                "pid": pid.to_string(),
                "name": process.name().to_string_lossy(),
                "memory_usage": process.memory().to_string(),
                "virtual_memory": process.virtual_memory().to_string(),
                "cpu_usage": process.cpu_usage().to_string(),
                "start_time": process.start_time().to_string(),
                "run_time": process.run_time().to_string()
            })
        }).collect();
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn info() {
        let info = super::System::new().unwrap().info();
        assert_eq!(info["hardware_info"].as_object().unwrap().len(), 12);
        let pid = std::process::id().to_string();
        assert!(info["processes"].as_array().unwrap().iter().any(|p| p["pid"] == pid.as_str()));
    }
}
