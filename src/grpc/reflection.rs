//! Server reflection: asking a gRPC server for its own service definitions, so a call needs no local `.proto` file.
//!
//! The messages are the reflection service's own (`grpc.reflection.v1`, which `v1alpha` shares on the wire), written
//! out here so no generated code is needed.

use super::*;
use prost_reflect::prost_types::{FileDescriptorProto, FileDescriptorSet};
use std::collections::BTreeMap;

#[derive(Clone, PartialEq, prost::Message)]
struct ReflectionRequest {
    #[prost(string, tag = "1")]
    host: String,
    #[prost(oneof = "Ask", tags = "3, 4, 7")]
    ask: Option<Ask>,
}

#[derive(Clone, PartialEq, prost::Oneof)]
enum Ask {
    #[prost(string, tag = "3")]
    FileByFilename(String),
    #[prost(string, tag = "4")]
    FileContainingSymbol(String),
    #[prost(string, tag = "7")]
    ListServices(String),
}

#[derive(Clone, PartialEq, prost::Message)]
struct ReflectionResponse {
    #[prost(oneof = "Answer", tags = "4, 6, 7")]
    answer: Option<Answer>,
}

#[derive(Clone, PartialEq, prost::Oneof)]
enum Answer {
    #[prost(message, tag = "4")]
    Files(FileDescriptorResponse),
    #[prost(message, tag = "6")]
    Services(ListServiceResponse),
    #[prost(message, tag = "7")]
    Error(ErrorResponse),
}

#[derive(Clone, PartialEq, prost::Message)]
struct FileDescriptorResponse {
    #[prost(bytes = "vec", repeated, tag = "1")]
    file_descriptor_proto: Vec<Vec<u8>>,
}

#[derive(Clone, PartialEq, prost::Message)]
struct ListServiceResponse {
    #[prost(message, repeated, tag = "1")]
    service: Vec<ServiceName>,
}

#[derive(Clone, PartialEq, prost::Message)]
struct ServiceName {
    #[prost(string, tag = "1")]
    name: String,
}

#[derive(Clone, PartialEq, prost::Message)]
struct ErrorResponse {
    #[prost(int32, tag = "1")]
    error_code: i32,
    #[prost(string, tag = "2")]
    error_message: String,
}

const PATHS: [&str; 2] = [
    "/grpc.reflection.v1.ServerReflection/ServerReflectionInfo",
    "/grpc.reflection.v1alpha.ServerReflection/ServerReflectionInfo",
];

/// Ask the server at `address` for its services and their definitions. Blocking; runs on its own thread.
pub fn reflect(address: String, opts: CallOptions) -> Result<(DescriptorPool, Vec<MethodInfo>), String> {
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|e| e.to_string())?;
            rt.block_on(reflect_async(&address, &opts))
        })
        .map_err(|e| e.to_string())?
        .join()
        .map_err(|_| "reflection worker crashed".to_string())?
}

async fn reflect_async(address: &str, opts: &CallOptions) -> Result<(DescriptorPool, Vec<MethodInfo>), String> {
    let mut log = vec![];
    let channel = connect(address, &opts.tls, &mut log).await?;
    let mut last = String::new();
    for path in PATHS {
        match fetch(channel.clone(), path, &opts.metadata).await {
            Ok(files) => return pool_from(files),
            // A server with only the other version answers Unimplemented; try it before giving up.
            Err((tonic::Code::Unimplemented, msg)) => last = msg,
            Err((_, msg)) => return Err(msg),
        }
    }
    Err(format!("the server does not offer reflection ({last})"))
}

/// One reflection conversation: list the services, then ask for the files that define them and any file they import
/// that has not come back yet.
async fn fetch(
    channel: tonic::transport::Channel,
    path: &str,
    metadata: &[(String, String)],
) -> Result<BTreeMap<String, FileDescriptorProto>, (tonic::Code, String)> {
    let fail = |msg: String| (tonic::Code::Unknown, msg);
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel::<Vec<u8>>();
    let mut request = tonic::Request::new(tokio_stream::wrappers::UnboundedReceiverStream::new(rx));
    apply_metadata(&mut request, metadata).map_err(fail)?;
    let mut client = tonic::client::Grpc::new(channel);
    client
        .ready()
        .await
        .map_err(|e| fail(format!("connection not ready: {e}")))?;
    let pq: http::uri::PathAndQuery = path.parse().map_err(|e| fail(format!("{e}")))?;
    let ask = |a: Ask| {
        ReflectionRequest {
            host: String::new(),
            ask: Some(a),
        }
        .encode_to_vec()
    };
    tx.send(ask(Ask::ListServices(String::new())))
        .map_err(|e| fail(e.to_string()))?;
    let mut replies = client
        .streaming(request, pq, RawCodec)
        .await
        .map_err(|s| (s.code(), format!("{:?}: {}", s.code(), s.message())))?
        .into_inner();
    let services = services_in(next_answer(&mut replies).await?).map_err(fail)?;
    let mut files: BTreeMap<String, FileDescriptorProto> = BTreeMap::new();
    let mut asked: Vec<String> = vec![];
    let mut queue: Vec<Ask> = services.into_iter().map(Ask::FileContainingSymbol).collect();
    while let Some(a) = queue.pop() {
        tx.send(ask(a)).map_err(|e| fail(e.to_string()))?;
        add_files(next_answer(&mut replies).await?, &mut files).map_err(fail)?;
        for dep in missing_imports(&files, &asked) {
            asked.push(dep.clone());
            queue.push(Ask::FileByFilename(dep));
        }
    }
    drop(tx);
    Ok(files)
}

type Streaming = tonic::Streaming<Vec<u8>>;

/// The next reflection answer, or why there is none.
async fn next_answer(replies: &mut Streaming) -> Result<Answer, (tonic::Code, String)> {
    let fail = |msg: String| (tonic::Code::Unknown, msg);
    match tokio::time::timeout(std::time::Duration::from_secs(15), replies.message()).await {
        Err(_) => Err(fail("the server stopped answering reflection requests".into())),
        Ok(Err(s)) => Err((s.code(), format!("{:?}: {}", s.code(), s.message()))),
        Ok(Ok(None)) => Err(fail("the server ended the reflection call early".into())),
        Ok(Ok(Some(bytes))) => decode_answer(&bytes).map_err(fail),
    }
}

/// A reflection answer from its bytes.
fn decode_answer(bytes: &[u8]) -> Result<Answer, String> {
    ReflectionResponse::decode(bytes)
        .map_err(|e| format!("unreadable reflection answer: {e}"))?
        .answer
        .ok_or_else(|| "an empty reflection answer".into())
}

fn reflection_error(e: &ErrorResponse) -> String {
    format!("reflection error {}: {}", e.error_code, e.error_message)
}

/// The services named in an answer to "list services", leaving out reflection itself.
fn services_in(a: Answer) -> Result<Vec<String>, String> {
    match a {
        Answer::Services(list) => Ok(list
            .service
            .into_iter()
            .map(|s| s.name)
            .filter(|s| !s.starts_with("grpc.reflection."))
            .collect()),
        Answer::Error(e) => Err(reflection_error(&e)),
        Answer::Files(_) => Err("the server answered a service list with files".into()),
    }
}

/// Keep the file descriptors in an answer to a file request.
fn add_files(a: Answer, files: &mut BTreeMap<String, FileDescriptorProto>) -> Result<(), String> {
    match a {
        Answer::Files(f) => {
            for raw in f.file_descriptor_proto {
                let fd =
                    FileDescriptorProto::decode(&raw[..]).map_err(|e| format!("unreadable file descriptor: {e}"))?;
                files.insert(fd.name().to_string(), fd);
            }
            Ok(())
        }
        Answer::Error(e) => Err(reflection_error(&e)),
        Answer::Services(_) => Err("the server answered a file request with services".into()),
    }
}

/// Files that the files so far import but that have neither come back nor been asked for.
fn missing_imports(files: &BTreeMap<String, FileDescriptorProto>, asked: &[String]) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for dep in files.values().flat_map(|fd| &fd.dependency) {
        if !files.contains_key(dep) && !asked.contains(dep) && !out.contains(dep) {
            out.push(dep.clone());
        }
    }
    out
}

/// The pool built from the files a server sent.
fn pool_from(files: BTreeMap<String, FileDescriptorProto>) -> Result<(DescriptorPool, Vec<MethodInfo>), String> {
    let set = FileDescriptorSet {
        file: files.into_values().collect(),
    };
    let pool = DescriptorPool::from_file_descriptor_set(set).map_err(|e| format!("{e}"))?;
    methods_of(pool, "the server lists no services besides reflection")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_service_list_request_encodes_like_the_reflection_service_expects() {
        let bytes = ReflectionRequest {
            host: String::new(),
            ask: Some(Ask::ListServices(String::new())),
        }
        .encode_to_vec();
        assert_eq!(bytes, [0x3a, 0x00], "field 7, an empty string");
        let answer = ReflectionResponse {
            answer: Some(Answer::Services(ListServiceResponse {
                service: vec![ServiceName { name: "t.Echo".into() }],
            })),
        };
        let back = ReflectionResponse::decode(&answer.encode_to_vec()[..]).unwrap();
        assert_eq!(back, answer);
    }

    #[test]
    fn a_pool_without_services_is_refused() {
        let err = pool_from(BTreeMap::new()).unwrap_err();
        assert!(err.contains("no services"), "{err}");
    }

    fn error(code: i32, msg: &str) -> Answer {
        Answer::Error(ErrorResponse {
            error_code: code,
            error_message: msg.into(),
        })
    }

    #[test]
    fn answers_that_do_not_fit_the_question_are_explained() {
        assert_eq!(services_in(error(5, "nope")).unwrap_err(), "reflection error 5: nope");
        let files = || Answer::Files(FileDescriptorResponse::default());
        assert!(services_in(files()).unwrap_err().contains("with files"));
        let mut kept = BTreeMap::new();
        assert_eq!(
            add_files(error(2, "x"), &mut kept).unwrap_err(),
            "reflection error 2: x"
        );
        let services = Answer::Services(ListServiceResponse::default());
        assert!(add_files(services, &mut kept).unwrap_err().contains("with services"));
        let bad = Answer::Files(FileDescriptorResponse {
            file_descriptor_proto: vec![vec![0xff, 0xff]],
        });
        assert!(
            add_files(bad, &mut kept)
                .unwrap_err()
                .contains("unreadable file descriptor")
        );
    }

    #[test]
    fn reflection_itself_is_not_listed_as_a_service() {
        let list = Answer::Services(ListServiceResponse {
            service: ["grpc.reflection.v1.ServerReflection", "t.Echo"]
                .map(|n| ServiceName { name: n.into() })
                .to_vec(),
        });
        assert_eq!(services_in(list).unwrap(), ["t.Echo"]);
    }

    #[test]
    fn answer_bytes_that_are_broken_or_empty_are_refused() {
        assert!(
            decode_answer(&[0xff])
                .unwrap_err()
                .contains("unreadable reflection answer")
        );
        assert_eq!(decode_answer(&[]).unwrap_err(), "an empty reflection answer");
    }

    #[test]
    fn imports_are_asked_for_once() {
        let fd = |name: &str, deps: &[&str]| FileDescriptorProto {
            name: Some(name.into()),
            dependency: deps.iter().map(|d| (*d).to_string()).collect(),
            ..Default::default()
        };
        let mut files = BTreeMap::new();
        files.insert("a.proto".to_string(), fd("a.proto", &["b.proto", "c.proto"]));
        files.insert("b.proto".to_string(), fd("b.proto", &["c.proto"]));
        assert_eq!(missing_imports(&files, &[]), ["c.proto"]);
        assert!(missing_imports(&files, &["c.proto".into()]).is_empty());
        let raw = fd("c.proto", &[]).encode_to_vec();
        add_files(
            Answer::Files(FileDescriptorResponse {
                file_descriptor_proto: vec![raw],
            }),
            &mut files,
        )
        .unwrap();
        assert!(missing_imports(&files, &[]).is_empty());
    }
}
