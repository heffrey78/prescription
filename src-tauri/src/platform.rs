use std::path::Path;
use std::env;
use serde::{Deserialize, Serialize};

/// Platform-specific configuration and utilities
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlatformConfig {
    pub os: String,
    pub arch: String,
    pub data_dir: String,
    pub config_dir: String,
    pub cache_dir: String,
    pub log_dir: String,
    pub default_ollama_host: String,
}

impl PlatformConfig {
    /// Create platform configuration based on current environment
    pub fn new() -> Self {
        let os = env::consts::OS.to_string();
        let arch = env::consts::ARCH.to_string();
        
        // Platform-specific default directories
        let (data_dir, config_dir, cache_dir, log_dir) = match os.as_str() {
            "windows" => {
                let appdata = env::var("APPDATA").unwrap_or_else(|_| {
                    format!("{}\\AppData\\Roaming", 
                        env::var("USERPROFILE").unwrap_or_else(|_| "C:\\Users\\Default".to_string()))
                });
                let localappdata = env::var("LOCALAPPDATA").unwrap_or_else(|_| {
                    format!("{}\\AppData\\Local", 
                        env::var("USERPROFILE").unwrap_or_else(|_| "C:\\Users\\Default".to_string()))
                });
                
                (
                    format!("{}\\Prescription", appdata),
                    format!("{}\\Prescription", appdata),
                    format!("{}\\Prescription\\Cache", localappdata),
                    format!("{}\\Prescription\\Logs", localappdata),
                )
            }
            "macos" => {
                let home = env::var("HOME").unwrap_or_else(|_| "/Users/default".to_string());
                (
                    format!("{}/Library/Application Support/Prescription", home),
                    format!("{}/Library/Preferences/Prescription", home),
                    format!("{}/Library/Caches/Prescription", home),
                    format!("{}/Library/Logs/Prescription", home),
                )
            }
            _ => {
                // Linux and other Unix-like systems
                let home = env::var("HOME").unwrap_or_else(|_| "/home/default".to_string());
                let xdg_data_home = env::var("XDG_DATA_HOME")
                    .unwrap_or_else(|_| format!("{}/.local/share", home));
                let xdg_config_home = env::var("XDG_CONFIG_HOME")
                    .unwrap_or_else(|_| format!("{}/.config", home));
                let xdg_cache_home = env::var("XDG_CACHE_HOME")
                    .unwrap_or_else(|_| format!("{}/.cache", home));
                
                (
                    format!("{}/prescription", xdg_data_home),
                    format!("{}/prescription", xdg_config_home),
                    format!("{}/prescription", xdg_cache_home),
                    format!("{}/prescription/logs", xdg_cache_home),
                )
            }
        };
        
        // Platform-specific Ollama default host
        let default_ollama_host = match os.as_str() {
            "windows" => "http://127.0.0.1:11434".to_string(),
            "macos" => "http://127.0.0.1:11434".to_string(),
            _ => "http://localhost:11434".to_string(),
        };
        
        Self {
            os,
            arch,
            data_dir,
            config_dir,
            cache_dir,
            log_dir,
            default_ollama_host,
        }
    }
    
    /// Ensure all platform directories exist
    pub fn ensure_directories(&self) -> Result<(), std::io::Error> {
        for dir in [&self.data_dir, &self.config_dir, &self.cache_dir, &self.log_dir] {
            std::fs::create_dir_all(dir)?;
        }
        Ok(())
    }
    
    /// Get platform-specific database path
    pub fn database_path(&self) -> String {
        format!("{}/prescription.db", self.data_dir)
    }
    
    /// Get platform-specific log file path
    pub fn log_file_path(&self) -> String {
        format!("{}/prescription.log", self.log_dir)
    }
    
    /// Get platform-specific config file path
    pub fn config_file_path(&self) -> String {
        format!("{}/config.json", self.config_dir)
    }
    
    /// Get platform-specific cache directory for embeddings
    pub fn embeddings_cache_dir(&self) -> String {
        format!("{}/embeddings", self.cache_dir)
    }
    
    /// Normalize file path for current platform
    pub fn normalize_path<P: AsRef<Path>>(path: P) -> String {
        let path = path.as_ref();
        match env::consts::OS {
            "windows" => path.to_string_lossy().replace('/', "\\"),
            _ => path.to_string_lossy().replace('\\', "/"),
        }
    }
    
    /// Check if we're running on Windows
    pub fn is_windows(&self) -> bool {
        self.os == "windows"
    }
    
    /// Check if we're running on macOS
    pub fn is_macos(&self) -> bool {
        self.os == "macos"
    }
    
    /// Check if we're running on Linux
    pub fn is_linux(&self) -> bool {
        self.os == "linux"
    }
    
    /// Get platform-specific file extension for executables
    pub fn executable_extension(&self) -> &'static str {
        if self.is_windows() {
            ".exe"
        } else {
            ""
        }
    }
    
    /// Get platform-specific maximum file path length
    pub fn max_path_length(&self) -> usize {
        match self.os.as_str() {
            "windows" => 260, // Traditional Windows MAX_PATH
            _ => 4096, // Most Unix-like systems
        }
    }
    
    /// Check if a file path is valid for the current platform
    pub fn is_valid_path<P: AsRef<Path>>(&self, path: P) -> bool {
        let path_str = path.as_ref().to_string_lossy();
        
        // Check length
        if path_str.len() > self.max_path_length() {
            return false;
        }
        
        // Check for platform-specific invalid characters
        if self.is_windows() {
            // Windows reserved characters
            const INVALID_CHARS: &[char] = &['<', '>', ':', '"', '|', '?', '*'];
            if path_str.chars().any(|c| INVALID_CHARS.contains(&c) || (c as u32) < 32) {
                return false;
            }
            
            // Windows reserved names
            const RESERVED_NAMES: &[&str] = &[
                "CON", "PRN", "AUX", "NUL",
                "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9",
                "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9"
            ];
            
            let filename = path.as_ref()
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("");
            
            if RESERVED_NAMES.iter().any(|&name| {
                filename.eq_ignore_ascii_case(name) || 
                filename.to_uppercase().starts_with(&format!("{}.", name))
            }) {
                return false;
            }
        }
        
        true
    }
    
    /// Get platform-specific temporary directory
    pub fn temp_dir(&self) -> String {
        match self.os.as_str() {
            "windows" => {
                env::var("TEMP")
                    .or_else(|_| env::var("TMP"))
                    .unwrap_or_else(|_| "C:\\Windows\\Temp".to_string())
            }
            _ => {
                env::var("TMPDIR")
                    .unwrap_or_else(|_| "/tmp".to_string())
            }
        }
    }
    
    /// Get platform information as a formatted string
    pub fn platform_info(&self) -> String {
        format!("{}-{}", self.os, self.arch)
    }
}

impl Default for PlatformConfig {
    fn default() -> Self {
        Self::new()
    }
}

/// Platform-specific error handling utilities
pub mod error {
    use std::io;
    
    /// Convert IO errors to platform-appropriate error messages
    pub fn format_io_error(err: &io::Error) -> String {
        match err.kind() {
            io::ErrorKind::NotFound => "File or directory not found".to_string(),
            io::ErrorKind::PermissionDenied => {
                #[cfg(windows)]
                return "Access denied. Try running as administrator or check file permissions.".to_string();
                #[cfg(not(windows))]
                return "Permission denied. Check file permissions or try running with sudo.".to_string();
            }
            io::ErrorKind::AlreadyExists => "File or directory already exists".to_string(),
            io::ErrorKind::InvalidInput => "Invalid file path or name".to_string(),
            io::ErrorKind::InvalidData => "File contains invalid data".to_string(),
            io::ErrorKind::TimedOut => "Operation timed out".to_string(),
            io::ErrorKind::WriteZero => "Failed to write data".to_string(),
            io::ErrorKind::Interrupted => "Operation was interrupted".to_string(),
            io::ErrorKind::UnexpectedEof => "Unexpected end of file".to_string(),
            _ => format!("IO error: {}", err),
        }
    }
    
    /// Check if an error is recoverable
    pub fn is_recoverable_error(err: &io::Error) -> bool {
        matches!(err.kind(), 
            io::ErrorKind::Interrupted | 
            io::ErrorKind::TimedOut |
            io::ErrorKind::WouldBlock
        )
    }
}

/// Platform-specific utilities
pub mod utils {
    use super::*;
    
    /// Get the current user's username
    pub fn get_username() -> String {
        env::var("USER")
            .or_else(|_| env::var("USERNAME"))
            .unwrap_or_else(|_| "unknown".to_string())
    }
    
    /// Get the current hostname
    pub fn get_hostname() -> String {
        env::var("HOSTNAME")
            .or_else(|_| env::var("COMPUTERNAME"))
            .unwrap_or_else(|_| "localhost".to_string())
    }
    
    /// Check if we're running in a development environment
    pub fn is_development() -> bool {
        cfg!(debug_assertions) || env::var("NODE_ENV") == Ok("development".to_string())
    }
    
    /// Check if we're running as an elevated user (admin/root)
    pub fn is_elevated() -> bool {
        #[cfg(windows)]
        {
            // On Windows, check if running as administrator
            // This is a simplified check - in practice you'd want to use Windows APIs
            false
        }
        #[cfg(unix)]
        {
            // On Unix-like systems, check if running as root
            // Note: This requires the libc crate to be added to dependencies
            env::var("USER") == Ok("root".to_string()) || env::var("SUDO_USER").is_ok()
        }
        #[cfg(not(any(windows, unix)))]
        {
            false
        }
    }
    
    /// Get the application's executable path
    pub fn get_executable_path() -> Result<String, Box<dyn std::error::Error>> {
        let exe_path = env::current_exe()?;
        Ok(exe_path.to_string_lossy().to_string())
    }
    
    /// Get platform-specific path separator
    pub fn path_separator() -> char {
        std::path::MAIN_SEPARATOR
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_platform_config_creation() {
        let config = PlatformConfig::new();
        assert!(!config.os.is_empty());
        assert!(!config.arch.is_empty());
        assert!(!config.data_dir.is_empty());
        assert!(!config.default_ollama_host.is_empty());
    }
    
    #[test]
    fn test_path_validation() {
        let config = PlatformConfig::new();
        
        // Valid paths
        assert!(config.is_valid_path("test.txt"));
        assert!(config.is_valid_path("folder/test.txt"));
        
        // Test platform-specific cases
        if config.is_windows() {
            // Invalid Windows paths
            assert!(!config.is_valid_path("test<file>.txt"));
            assert!(!config.is_valid_path("CON"));
            assert!(!config.is_valid_path("folder/CON.txt"));
        }
    }
    
    #[test]
    fn test_path_normalization() {
        let mixed_path = "folder\\subfolder/file.txt";
        let normalized = PlatformConfig::normalize_path(mixed_path);
        
        if cfg!(windows) {
            assert_eq!(normalized, "folder\\subfolder\\file.txt");
        } else {
            assert_eq!(normalized, "folder/subfolder/file.txt");
        }
    }
    
    #[test]
    fn test_directory_structure() {
        let config = PlatformConfig::new();
        
        // Ensure paths are absolute or properly formatted
        assert!(!config.data_dir.is_empty());
        assert!(!config.config_dir.is_empty());
        assert!(!config.cache_dir.is_empty());
        assert!(!config.log_dir.is_empty());
        
        // Check that generated paths are valid
        assert!(config.is_valid_path(&config.database_path()));
        assert!(config.is_valid_path(&config.log_file_path()));
        assert!(config.is_valid_path(&config.config_file_path()));
    }
}