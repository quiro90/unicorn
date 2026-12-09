//! Un panic queda en el registro con su mensaje y su ubicación; después sigue el hook anterior,
//! así el mensaje por stderr no cambia.
use std::any::Any;
use std::panic::Location;

pub(super) fn install() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let (message, location) = describe(info.payload(), info.location());
        crate::dev_log!(process, panic { message, location });
        previous(info);
    }));
}

/// El mensaje (los panics llevan `&str` o `String`) y `archivo:línea`.
fn describe(payload: &dyn Any, location: Option<&Location>) -> (String, Option<String>) {
    let message = payload
        .downcast_ref::<&str>()
        .map(|s| (*s).to_owned())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "(sin mensaje)".to_owned());
    let location = location.map(|l| format!("{}:{}", l.file(), l.line()));
    (message, location)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panic_is_described_by_its_message_and_place() {
        let payload = std::panic::catch_unwind(|| panic!("boom {}", 1)).unwrap_err();
        let here = Location::caller();
        let (message, location) = describe(payload.as_ref(), Some(here));
        assert_eq!(message, "boom 1");
        assert_eq!(location, Some(format!("{}:{}", here.file(), here.line())));
        let fixed: Box<dyn Any + Send> = Box::new("fixed");
        assert_eq!(describe(fixed.as_ref(), None), ("fixed".to_owned(), None));
    }
}
