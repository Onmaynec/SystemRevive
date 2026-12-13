use std::{io, process::Stdio, time::Duration};
use tokio::{io::{AsyncRead, AsyncReadExt}, process::Command, time::timeout};

const LIMIT: usize = 64 * 1024;

#[derive(Debug)]
pub struct RunError {
    pub code: &'static str,
    pub message: &'static str,
}

fn err(code: &'static str, message: &'static str) -> RunError {
    RunError { code, message }
}

async fn bounded<R: AsyncRead + Unpin>(mut pipe: R) -> io::Result<Vec<u8>> {
    let mut buf = Vec::new();
    (&mut pipe).take((LIMIT + 1) as u64).read_to_end(&mut buf).await?;
    if buf.len() > LIMIT {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "output limit exceeded"));
    }
    Ok(buf)
}

fn classify(program: &str, stderr: &[u8]) -> RunError {
    let s = String::from_utf8_lossy(stderr).to_ascii_lowercase();
    // Never return raw stderr: it may contain hostnames, usernames and paths.
    if program == "ssh" && (s.contains("host key verification failed") || s.contains("remote host identification has changed") || s.contains("no host key is known")) {
        err("SR-HOST-KEY", "SSH host key not trusted or changed; verify independently")
    } else if s.contains("unauthorized") || s.contains("permission denied") || s.contains("authentication failed") {
        err("SR-AUTH", "authorization or permission denied")
    } else if program == "adb" && s.contains("offline") {
        err("SR-ADB-OFFLINE", "ADB target offline")
    } else if program == "adb" && (s.contains("not found") || s.contains("no devices")) {
        err("SR-ADB-NOT-FOUND", "ADB target not found")
    } else if s.contains("connection refused") || s.contains("no route to host") || s.contains("could not resolve hostname") || s.contains("connection timed out") {
        err("SR-NETWORK", "network connection failed")
    } else {
        err("SR-EXIT", "command returned a nonzero exit status")
    }
}

pub async fn run(program: &str, args: &[String], seconds: u64) -> Result<String, RunError> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| if e.kind() == io::ErrorKind::NotFound {
            err("SR-TOOL-MISSING", "executable not found")
        } else { err("SR-SPAWN", "cannot start executable") })?;
    let stdout = child.stdout.take().ok_or_else(|| err("SR-IO", "missing stdout"))?;
    let stderr = child.stderr.take().ok_or_else(|| err("SR-IO", "missing stderr"))?;
    let result = timeout(Duration::from_secs(seconds), async {
        tokio::try_join!(bounded(stdout), bounded(stderr), child.wait())
    }).await;
    match result {
        Ok(Ok((out, _, status))) if status.success() =>
            String::from_utf8(out).map_err(|_| err("SR-ENCODING", "non-UTF-8 response")),
        Ok(Ok((_, stderr, _))) => Err(classify(program, &stderr)),
        other => {
            let _ = child.kill().await;
            match other {
                Err(_) => Err(err("SR-TIMEOUT", "command timed out")),
                Ok(Err(e)) if e.kind() == io::ErrorKind::InvalidData => Err(err("SR-OUTPUT-LIMIT", "output limit exceeded")),
                _ => Err(err("SR-IO", "process I/O failure")),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn output_limit() {
        assert!(bounded(&vec![0u8; LIMIT+1][..]).await.is_err());
        assert_eq!(bounded(&b"ok"[..]).await.unwrap(), b"ok");
    }
    #[tokio::test]
    async fn missing_executable() {
        assert_eq!(run("/nonexistent/systemrevive-test-tool", &[], 1).await.unwrap_err().code, "SR-TOOL-MISSING");
    }
    #[test]
    fn classifies_and_redacts() {
        assert_eq!(classify("ssh", b"Host key verification failed.").code, "SR-HOST-KEY");
        let e = classify("ssh", b"privateuser@privatehost: Permission denied");
        assert_eq!(e.code, "SR-AUTH");
        assert!(!e.message.contains("private"));
        assert_eq!(classify("adb", b"error: device offline").code, "SR-ADB-OFFLINE");
        assert_eq!(classify("ssh", b"Connection refused").code, "SR-NETWORK");
    }
}


/// Stream binary stdout to a caller-owned file, with bounded size and stderr.
/// A successful result still requires remote/local integrity verification.
pub async fn stream_file(program: &str, args: &[String], seconds: u64, limit: u64, file: std::fs::File) -> Result<(u64, String), RunError> {
    use sha2::{Digest, Sha256};
    use tokio::io::AsyncWriteExt;
    let mut child = Command::new(program).args(args)
        .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped())
        .kill_on_drop(true).spawn().map_err(|e| {
            if e.kind() == io::ErrorKind::NotFound { err("SR-TOOL-MISSING", "executable not found") }
            else { err("SR-SPAWN", "cannot start executable") }
        })?;
    let mut stdout = child.stdout.take().ok_or_else(|| err("SR-IO", "missing stdout"))?;
    let stderr = child.stderr.take().ok_or_else(|| err("SR-IO", "missing stderr"))?;
    let mut target = tokio::fs::File::from_std(file);
    let transfer = async {
        let mut hash = Sha256::new();
        let mut total = 0u64;
        let mut buf = [0u8; 32768];
        loop {
            let n = stdout.read(&mut buf).await?;
            if n == 0 { break; }
            total += n as u64;
            if total > limit {
                return Err(io::Error::new(io::ErrorKind::InvalidData, "file size limit exceeded"));
            }
            target.write_all(&buf[..n]).await?;
            hash.update(&buf[..n]);
        }
        target.flush().await?;
        target.sync_all().await?;
        Ok::<_, io::Error>((total, format!("{:x}", hash.finalize())))
    };
    let result = timeout(Duration::from_secs(seconds), async {
        tokio::try_join!(transfer, bounded(stderr), child.wait())
    }).await;
    match result {
        Ok(Ok((data, _, status))) if status.success() => Ok(data),
        Ok(Ok((_, stderr, _))) => Err(classify(program, &stderr)),
        other => {
            let _ = child.kill().await;
            match other {
                Err(_) => Err(err("SR-TIMEOUT", "file transfer timed out")),
                Ok(Err(e)) if e.kind() == io::ErrorKind::InvalidData => Err(err("SR-OUTPUT-LIMIT", "file or stderr size limit exceeded")),
                _ => Err(err("SR-IO", "file transfer I/O failure")),
            }
        }
    }
}
