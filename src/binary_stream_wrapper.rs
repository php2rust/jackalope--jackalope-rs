//! Upstream: jackalope/jackalope src/Jackalope/BinaryStreamWrapper.php

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};

use php2rs_compatibility_tools::value::stream::{
    self, CustomStream, Resource, fclose, feof, fflush, fread, fseek, fstat, ftell, fwrite,
    register_url_opener,
};
use php2rs_compatibility_tools::value::url::parse_url;
use php2rs_compatibility_tools::value::{PhpArray, Thrown};
use php2rs_phpcr_phpcr::poison::IgnorePoison;

use crate::Session;

/// The streams of properties with many values, by the token in the URL. One
/// call to the transport gives all streams of a property.
static MULTI_VALUES: LazyLock<Mutex<HashMap<String, Vec<Resource>>>> =
    LazyLock::new(Mutex::default);

/// Makes the `jackalope` URLs open a [`BinaryStreamWrapper`].
pub fn register() {
    register_url_opener("jackalope", |url, _mode| {
        Ok(Some(Resource::custom(BinaryStreamWrapper::new(url))))
    });
}

/// The stream of a binary value, which is read from the backend at its first
/// use.
///
/// The URL is `jackalope://[token@]session[:number]/path/of/property`. The
/// token and the number are there for a property with many values. The first
/// number is 1.
#[derive(Debug)]
pub struct BinaryStreamWrapper {
    path: Vec<u8>,
    stream: Option<Resource>,
}

impl BinaryStreamWrapper {
    /// Makes the stream of a URL.
    #[must_use]
    pub fn new(path: &[u8]) -> Self {
        Self {
            path: path.to_owned(),
            stream: None,
        }
    }

    fn stream(&mut self) -> Result<Resource, Thrown> {
        if let Some(stream) = &self.stream {
            return Ok(stream.clone());
        }
        let url = parse_url(&self.path).unwrap_or_default();
        let text = |part: &Option<Vec<u8>>| {
            part.as_ref()
                .map(|part| String::from_utf8_lossy(part).into_owned())
        };
        let session = Session::get_session_from_registry(&text(&url.host).unwrap_or_default())
            .ok_or_else(|| {
                logic_error("Trying to read a stream from a closed transport".to_owned())
            })?;
        let mut property_path = text(&url.path).unwrap_or_default();
        match text(&url.query).filter(|query| !matches!(query.as_str(), "" | "0")) {
            Some(query) => property_path.extend(["?", &query]),
            None if self.path.ends_with(b"?") => property_path.push('?'),
            None => {}
        }
        let object_manager = Arc::clone(session.get_object_manager());
        let stream = if let Some(token) = text(&url.user) {
            let known = MULTI_VALUES.lock().ignore_poison().get(&token).cloned();
            let streams = if let Some(streams) = known {
                streams
            } else {
                let streams = object_manager.get_binary_stream(&property_path)?.into_vec();
                MULTI_VALUES
                    .lock()
                    .ignore_poison()
                    .insert(token.clone(), streams.clone());
                streams
            };
            let index = url.port.unwrap_or(1) - 1;
            usize::try_from(index)
                .ok()
                .and_then(|index| streams.get(index))
                .cloned()
                .ok_or_else(|| {
                    logic_error(format!(
                        "Trying to read a stream from a non existent token '{token}' or token index '{index}'."
                    ))
                })?
        } else {
            object_manager
                .get_binary_stream(&property_path)?
                .one()
                .ok_or_else(|| {
                    Thrown::new(
                        "TypeError",
                        "fread(): Argument #1 ($stream) must be of type resource, array given",
                        0,
                    )
                })?
        };
        self.stream = Some(stream.clone());
        Ok(stream)
    }
}

fn logic_error(message: String) -> Thrown {
    Thrown::new("LogicException", message, 0)
}

impl CustomStream for BinaryStreamWrapper {
    fn read(&mut self, length: usize) -> Result<Option<Vec<u8>>, Thrown> {
        let length = i64::try_from(length).unwrap_or(i64::MAX);
        Ok(fread(&self.stream()?, length)?.map(|bytes| bytes.as_bytes().to_owned()))
    }

    fn write(&mut self, bytes: &[u8]) -> Result<Option<i64>, Thrown> {
        fwrite(&self.stream()?, bytes)
    }

    fn eof(&mut self) -> Result<bool, Thrown> {
        feof(&self.stream()?)
    }

    fn tell(&mut self) -> Option<i64> {
        let stream = self.stream().ok()?;
        ftell(&stream).ok().flatten()
    }

    fn seek(&mut self, offset: i64, whence: i64) -> Result<i64, Thrown> {
        fseek(&self.stream()?, offset, whence)
    }

    fn stat(&mut self) -> Result<Option<PhpArray>, Thrown> {
        fstat(&self.stream()?)
    }

    fn contents(&mut self, length: Option<usize>) -> Result<Option<Vec<u8>>, Thrown> {
        let length = length.map(|length| i64::try_from(length).unwrap_or(i64::MAX));
        let contents = stream::stream_get_contents(&self.stream()?, length, -1)?;
        Ok(contents.map(|bytes| bytes.as_bytes().to_owned()))
    }

    fn flush(&mut self) -> Result<bool, Thrown> {
        self.stream.as_ref().map_or(Ok(false), fflush)
    }

    fn close(&mut self) {
        if let Some(stream) = self.stream.take()
            && stream.is_open()
        {
            // The stream is gone for the user, also after an error.
            let _ = fclose(&stream);
        }
    }

    fn meta_data(&mut self) -> PhpArray {
        PhpArray::new()
    }
}
