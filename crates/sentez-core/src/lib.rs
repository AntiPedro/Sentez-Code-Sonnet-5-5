//! Sentez Code çekirdeği.
//!
//! Arayüzden bağımsızdır: model akışı (`api`), ajan döngüsü (`agent`), araçlar (`tools`),
//! yapılandırma (`config`), oturum kaydı (`session`) ve masaüstü uygulamasının kullandığı
//! oturum motoru (`engine`) burada yaşar.

pub mod agent;
pub mod api;
pub mod config;
pub mod engine;
pub mod prompt;
pub mod session;
pub mod tools;
pub mod util;
