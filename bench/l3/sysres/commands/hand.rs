pub struct Command {
    pub file: String,
    pub args: Vec<String>,
    pub timeout: i64,
    pub locale: String,
    pub cap: i64,
    pub kill: String,
    pub hidden: bool,
}
pub fn command(
    kind: &str,
    platform: &str,
    shell: &str,
    mount: &str,
    pid: usize,
) -> Option<Command> {
    let mut file = "ps".to_owned();
    let mut timeout = 3000;
    let mut args = Vec::new();
    if platform == "win32" && matches!(kind, "table" | "disks" | "counters" | "inventory") {
        file = shell.to_owned();
        timeout = 8000;
        args.push("-NoProfile".to_owned());
        args.push("-NonInteractive".to_owned());
        args.push("-Command".to_owned());
        args.push(
            match kind {
                "table" => TABLE,
                "disks" => DISKS,
                "counters" => COUNTERS,
                _ => INVENTORY,
            }
            .to_owned(),
        );
    } else if kind == "table" || kind == "starts" {
        args.push("-ax".to_owned());
        args.push("-o".to_owned());
        args.push(
            if kind == "table" {
                "pid=,ppid=,pgid=,pcpu=,rss=,lstart="
            } else {
                "pid=,lstart="
            }
            .to_owned(),
        );
    } else if kind == "start" {
        args.push("-p".to_owned());
        args.push(pid.to_string());
        args.push("-o".to_owned());
        args.push("lstart=".to_owned());
    } else if platform == "darwin" && kind == "disks" {
        file = "/bin/df".to_owned();
        args.push("-kPl".to_owned());
    } else if platform == "darwin" && kind == "volume" {
        file = "/usr/sbin/diskutil".to_owned();
        args.push("info".to_owned());
        args.push(mount.to_owned());
    } else if platform == "darwin" && kind == "apple" {
        file = "/usr/sbin/ioreg".to_owned();
        args.push("-r".to_owned());
        args.push("-d".to_owned());
        args.push("1".to_owned());
        args.push("-c".to_owned());
        args.push("IOAccelerator".to_owned());
    } else if kind == "apps" {
        file = "nvidia-smi".to_owned();
        args.push("-q".to_owned());
        args.push("-d".to_owned());
        args.push("PIDS".to_owned());
    } else if kind == "usage" || kind == "devices" {
        file = "nvidia-smi".to_owned();
        args.push(
            if kind == "usage" {
                "--query-gpu=uuid,utilization.gpu,memory.used"
            } else {
                "--query-gpu=uuid,name,memory.total"
            }
            .to_owned(),
        );
        args.push("--format=csv,noheader,nounits".to_owned());
    } else {
        return None;
    }
    Some(Command {
        file,
        args,
        timeout,
        locale: "C".into(),
        cap: 2097152,
        kill: "SIGKILL".into(),
        hidden: true,
    })
}
const TABLE: &str = "$c = @{}; Get-CimInstance Win32_PerfFormattedData_PerfProc_Process -ErrorAction SilentlyContinue | ForEach-Object { $c[[int]$_.IDProcess] = [int64]$_.PercentProcessorTime }; Get-CimInstance Win32_Process | ForEach-Object { $t = 0; if ($_.CreationDate) { $t = $_.CreationDate.ToUniversalTime().Ticks }; $u = $c[[int]$_.ProcessId]; \"$($_.ProcessId),$($_.ParentProcessId),$($_.WorkingSetSize),$t,$u\" }";
const COUNTERS: &str = "Get-CimInstance Win32_PerfFormattedData_GPUPerformanceCounters_GPUEngine -ErrorAction Stop | ForEach-Object { 'E;' + $_.Name + ';' + [int64]$_.UtilizationPercentage }; Get-CimInstance Win32_PerfFormattedData_GPUPerformanceCounters_GPUAdapterMemory -ErrorAction SilentlyContinue | ForEach-Object { 'M;' + $_.Name + ';' + [int64]$_.DedicatedUsage }; Get-CimInstance Win32_PerfFormattedData_GPUPerformanceCounters_GPUProcessMemory -ErrorAction SilentlyContinue | ForEach-Object { 'P;' + $_.Name + ';' + [int64]$_.DedicatedUsage }";
const DISKS: &str = "[Console]::OutputEncoding=[System.Text.Encoding]::UTF8; $v=@(try{Get-Disk -ErrorAction Stop | Where-Object BusType -eq 'File Backed Virtual' | Get-Partition -ErrorAction Stop | ForEach-Object { [string]$_.DriveLetter }}catch{exit 1}); Get-CimInstance Win32_LogicalDisk -Filter 'DriveType=2 OR DriveType=3' | Where-Object { $v -notcontains $_.DeviceID.TrimEnd(':') } | ForEach-Object { $_.DeviceID + ';' + $_.VolumeName }";
const INVENTORY: &str = "Get-ChildItem 'HKLM:\\SOFTWARE\\Microsoft\\DirectX' -ErrorAction SilentlyContinue | ForEach-Object { $p = Get-ItemProperty -LiteralPath $_.PSPath -ErrorAction SilentlyContinue; if ($p -and $null -ne $p.AdapterLuid) { 'D;' + [int64]$p.AdapterLuid + ';' + [int64]$p.VendorId + ';' + [int64]$p.DedicatedVideoMemory + ';' + $p.Description } }";

pub struct PressureCommand {
    pub file: String,
    pub args: Vec<String>,
    pub timeout: i64,
}
pub fn pressure_command(platform: &str) -> Option<PressureCommand> {
    if platform != "darwin" {
        return None;
    }
    let mut args = Vec::new();
    args.push("-n".to_owned());
    args.push("kern.memorystatus_vm_pressure_level".to_owned());
    Some(PressureCommand {
        file: "/usr/sbin/sysctl".into(),
        args,
        timeout: 500,
    })
}

pub fn stdout(success: bool, text: String) -> Option<String> {
    if success {
        Some(text)
    } else {
        None
    }
}
