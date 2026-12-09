use std::{io, process::Stdio, time::Duration};
use tokio::{io::{AsyncRead, AsyncReadExt}, process::Command, time::timeout};

const LIMIT: usize = 64 * 1024;

async fn bounded<R: AsyncRead + Unpin>(mut pipe: R) -> io::Result<Vec<u8>> {
    let mut buf = Vec::new();
    (&mut pipe).take((LIMIT + 1) as u64).read_to_end(&mut buf).await?;
    if buf.len() > LIMIT {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "output limit exceeded"));
    }
    Ok(buf)
}

pub async fn run(program: &str, args: &[String]) -> Result<String, String> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| if e.kind() == io::ErrorKind::NotFound {
            format!("{program}: executable not found")
        } else {
            format!("{program}: cannot start executable")
        })?;
    let stdout = child.stdout.take().ok_or("missing stdout")?;
    let stderr = child.stderr.take().ok_or("missing stderr")?;
    let result = timeout(Duration::from_secs(15), async {
        tokio::try_join!(bounded(stdout), bounded(stderr), child.wait())
    }).await;
    match result {
        Ok(Ok((out, _, status))) if status.success() =>
            String::from_utf8(out).map_err(|_| "non-UTF-8 response".into()),
        Ok(Ok((_, _, status))) => Err(format!("{program}: unsuccessful exit ({:?})", status.code())),
        other => {
            let _ = child.kill().await;
            match other {
                Err(_) => Err(format!("{program}: timeout")),
                _ => Err(format!("{program}: output limit or I/O failure")),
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
        assert!(run("/nonexistent/systemrevive-test-tool", &[]).await.is_err());
    }
}
