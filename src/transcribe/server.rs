//! A speech-to-text server chosen by the user, on this PC or online.
//!
//! It must speak OpenAI's format, which most speech servers copy.

use crate::settings::Settings;
use crate::{server_key, words};
use anyhow::{anyhow, bail, Context, Result};
use serde_json::Value;
use std::net::Ipv4Addr;
use std::time::Duration;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
use ureq::unversioned::multipart::{Form, Part};
use ureq::{Agent, Proxy};

const PATH: &str = "/audio/transcriptions";
const TRIES: u32 = 6;
const WAIT_BEFORE_RETRY: Duration = Duration::from_secs(2);
const LONGEST_CONNECT: Duration = Duration::from_secs(10);
const LONGEST_ANSWER: Duration = Duration::from_secs(300);
const MODEL_WITHOUT_LANGUAGE: &str = "gpt-transcribe";

/**
 * Sends the clips one by one.
 */
pub fn transcribe(clips: &[Vec<f32>], settings: &Settings, on_progress: &dyn Fn(usize)) -> Result<Vec<String>> {
    let url = full_address(&settings.server_address).context(super::NO_MODEL)?;
    let key = server_key::load()?;
    let tls = TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build();
    let agent: Agent = Agent::config_builder()
        .tls_config(tls)
        .http_status_as_error(false)
        .proxy(if is_this_pc(&settings.server_address) { None } else { Proxy::try_from_env() })
        .timeout_connect(Some(LONGEST_CONNECT))
        .timeout_global(Some(LONGEST_ANSWER))
        .build()
        .into();
    let mut texts = Vec::new();
    for clip in clips {
        texts.push(send_with_retries(&agent, &url, &key, &super::wav_bytes(clip)?, settings)?);
        on_progress(texts.len());
    }
    Ok(texts)
}

/**
 * Why a request failed, and whether trying again can help.
 */
struct Failure {
    reason: anyhow::Error,
    can_retry: bool,
}

/**
 * Sends one clip again when the server was busy, so a hiccup does not lose the meeting.
 */
fn send_with_retries(agent: &Agent, url: &str, key: &str, wav: &[u8], settings: &Settings) -> Result<String> {
    let mut tries = 1;
    loop {
        match send(agent, url, key, wav, settings) {
            Ok(text) => return Ok(text),
            Err(failure) if !failure.can_retry || tries == TRIES => return Err(failure.reason),
            Err(_) => std::thread::sleep(WAIT_BEFORE_RETRY * tries),
        }
        tries += 1;
    }
}

/**
 * Sends one clip and reads the text of the answer.
 */
fn send(agent: &Agent, url: &str, key: &str, wav: &[u8], settings: &Settings) -> Result<String, Failure> {
    let model = settings.server_model.trim();
    let prompt = words::prompt(settings);
    let sound = Part::bytes(wav).file_name("clip.wav").mime_str("audio/wav");
    let sound = sound.map_err(|error| Failure { reason: error.into(), can_retry: false })?;
    let mut form = Form::new().part("file", sound).text("response_format", "json").text("prompt", &prompt);
    if !model.is_empty() {
        form = form.text("model", model);
    }
    if !model.starts_with(MODEL_WITHOUT_LANGUAGE) {
        form = form.text("language", &settings.language);
    }
    let mut request = agent.post(url);
    if !key.is_empty() {
        request = request.header("Authorization", format!("Bearer {key}"));
    }
    let unreachable = |error| Failure { reason: anyhow!("no answer from {url}, is the server running? ({error})"), can_retry: true };
    let mut response = request.send(form).map_err(unreachable)?;
    let status = response.status().as_u16();
    let body = response.body_mut().read_to_string().map_err(unreachable)?;
    read_answer(status, &body).map_err(|reason| Failure { reason, can_retry: status == 429 || status >= 500 })
}

/**
 * Takes the text out of an answer, or explains the refusal in plain words.
 */
fn read_answer(status: u16, body: &str) -> Result<String> {
    let answer: Value = serde_json::from_str(body).unwrap_or_default();
    match status {
        200 => {
            let text = answer["text"].as_str().context("the server answered, but not with a transcript")?;
            Ok(super::whisper::remove_ghost_subtitles(text.split_whitespace().collect::<Vec<_>>().join(" ")))
        }
        401 | 403 => bail!("the server refused the key"),
        404 | 405 => bail!("this server has no speech-to-text at that address (chat servers like Ollama do not)"),
        _ => {
            let error = &answer["error"];
            let detail = error["message"].as_str().or(error.as_str()).unwrap_or(body);
            bail!("the server answered with error {status}: {}", detail.chars().take(200).collect::<String>())
        }
    }
}

/**
 * Completes what the user typed: "8000", "localhost:8000", ".../v1" or the whole address.
 *
 * Without "http" in front, only this PC and the home network are contacted
 * without encryption.
 */
fn full_address(typed: &str) -> Option<String> {
    let typed = typed.trim().trim_end_matches('/');
    if typed.is_empty() {
        return None;
    }
    let typed = if typed.parse::<u16>().is_ok() { format!("localhost:{typed}") } else { typed.to_string() };
    let address = match typed.contains("://") {
        true => typed,
        false if is_this_pc(&typed) || is_home_network(&typed) => format!("http://{typed}"),
        false => format!("https://{typed}"),
    };
    let after_host = address.split_once("://")?.1.split_once('/').map(|(_, path)| path);
    Some(match after_host {
        None => format!("{address}/v1{PATH}"),
        Some(path) if path.ends_with("v1") => format!("{address}{PATH}"),
        Some(_) => address,
    })
}

/**
 * True when the sound does not leave this computer.
 */
pub fn is_this_pc(address: &str) -> bool {
    let is_port = address.trim().parse::<u16>().is_ok();
    is_port || ["localhost", "127.0.0.1"].contains(&host(address).to_lowercase().as_str())
}

/**
 * True for the address of another computer in the same house.
 */
fn is_home_network(address: &str) -> bool {
    host(address).parse::<Ipv4Addr>().is_ok_and(|address| address.is_private())
}

/**
 * The computer's name in an address, without the port and the path.
 */
pub fn host(address: &str) -> &str {
    let address = address.trim();
    let rest = address.split_once("://").map_or(address, |(_, rest)| rest);
    let host_and_port = rest.split('/').next().unwrap_or_default();
    host_and_port.split(':').next().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    /**
     * People paste the address in many forms.
     */
    #[test]
    fn a_port_a_base_address_and_a_full_address_all_work() {
        let local = "http://localhost:8000/v1/audio/transcriptions";
        for typed in ["8000", "localhost:8000", "http://localhost:8000/", "http://localhost:8000/v1", local] {
            assert_eq!(full_address(typed).unwrap(), local);
        }
        let online = "https://api.example.com/openai/v1/audio/transcriptions";
        assert_eq!(full_address("api.example.com/openai/v1").unwrap(), online);
        assert_eq!(full_address("http://127.0.0.1:8080/inference").unwrap(), "http://127.0.0.1:8080/inference");
        assert_eq!(full_address("192.168.1.20:8000").unwrap(), "http://192.168.1.20:8000/v1/audio/transcriptions");
        assert_eq!(full_address("  "), None);
    }

    /**
     * The page warns when the sound leaves, so look-alike names must not pass.
     */
    #[test]
    fn only_this_computer_counts_as_local() {
        for local in ["8000", "localhost:8000", "http://127.0.0.1:8080/inference", "http://LOCALHOST/v1"] {
            assert!(is_this_pc(local), "{local}");
        }
        for elsewhere in ["https://api.openai.com/v1", "192.168.1.20:8000", "localhost.example.com", "http://127.0.0.1.example.com"] {
            assert!(!is_this_pc(elsewhere), "{elsewhere}");
        }
    }

    /**
     * The user sees these messages, so each common mistake has its own.
     */
    #[test]
    fn answers_become_text_or_a_clear_reason() {
        let reason = |status, body| read_answer(status, body).unwrap_err().to_string();
        assert_eq!(read_answer(200, r#"{"text":" Salut,\n ça va? "}"#).unwrap(), "Salut, ça va?");
        assert!(reason(200, "<html>").contains("not with a transcript"));
        assert!(reason(401, "").contains("key"));
        assert!(reason(404, "").contains("no speech-to-text"));
        assert!(reason(400, r#"{"error":{"message":"bad model"}}"#).contains("bad model"));
    }
}
