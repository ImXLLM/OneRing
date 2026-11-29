//! Android grounding and ADB command construction contracts.
//! No device, accessibility service, OCR engine, process executor or authorization is included.
use roxmltree::Document;

const MAX_XML_BYTES: usize = 1024 * 1024;
const MAX_XML_ELEMENTS: usize = 4096;
const MAX_TEXT_BYTES: usize = 4096;
const MAX_SERIAL_BYTES: usize = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AndroidHierarchyBackend {
    AccessibilityHelper,
    UiAutomator2Fallback,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeviceSize {
    pub width: u32,
    pub height: u32,
}
impl DeviceSize {
    /// # Errors
    /// A device with zero width or height has no valid coordinate space.
    pub const fn new(width: u32, height: u32) -> Result<Self, AndroidError> {
        if width == 0 || height == 0 {
            Err(AndroidError::InvalidDimensions)
        } else {
            Ok(Self { width, height })
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PixelPoint {
    pub x: u32,
    pub y: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub left: u32,
    pub top: u32,
    pub right: u32,
    pub bottom: u32,
}
impl Rect {
    fn center(self, size: DeviceSize) -> Result<PixelPoint, AndroidError> {
        if size.width == 0 || size.height == 0 {
            return Err(AndroidError::InvalidDimensions);
        }
        if self.left >= self.right
            || self.top >= self.bottom
            || self.right > size.width
            || self.bottom > size.height
        {
            return Err(AndroidError::InvalidBounds);
        }
        Ok(PixelPoint {
            x: self.left + (self.right - self.left) / 2,
            y: self.top + (self.bottom - self.top) / 2,
        })
    }
}
/// Project from 0..=1000 to screen pixels, clamping only the upper edge to size-1.
///
/// # Errors
/// Invalid dimensions or out-of-range normalized coordinates.
pub fn normalized_to_pixel(x: u16, y: u16, size: DeviceSize) -> Result<PixelPoint, AndroidError> {
    if size.width == 0 || size.height == 0 {
        return Err(AndroidError::InvalidDimensions);
    }
    if x > 1000 || y > 1000 {
        return Err(AndroidError::InvalidCoordinate);
    }
    let px = (u64::from(x) * u64::from(size.width) / 1000).min(u64::from(size.width - 1));
    let py = (u64::from(y) * u64::from(size.height) / 1000).min(u64::from(size.height - 1));
    Ok(PixelPoint {
        x: u32::try_from(px).map_err(|_| AndroidError::InvalidCoordinate)?,
        y: u32::try_from(py).map_err(|_| AndroidError::InvalidCoordinate)?,
    })
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AndroidError {
    XmlTooLarge,
    InvalidXml,
    TooManyNodes,
    InvalidBounds,
    InvalidDimensions,
    InvalidCoordinate,
    StaleObservation,
    IndexOutOfRange,
    MissingTarget,
    AmbiguousTarget,
    InvalidSelector,
    DeviceOffline,
    DeviceStatusUnknown,
    FallbackFailed,
    InvalidSerial,
    InvalidInputText,
    InvalidKey,
    InvalidDuration,
    InvalidLogCount,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccessibilityNode {
    /// Zero-based flattened document-order position, not Android's sibling `index` attribute.
    pub element_index: usize,
    pub text: String,
    pub content_description: String,
    pub resource_id: String,
    pub class_name: String,
    pub bounds: Option<Rect>,
    pub enabled: Option<bool>,
    pub clickable: Option<bool>,
}
fn parse_bool(s: Option<&str>) -> Option<bool> {
    match s {
        Some("true") => Some(true),
        Some("false") => Some(false),
        _ => None,
    }
}
fn parse_rect(s: &str) -> Result<Rect, AndroidError> {
    let body = s
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .ok_or(AndroidError::InvalidBounds)?;
    let (first, second) = body.split_once("][").ok_or(AndroidError::InvalidBounds)?;
    let (left, top) = first.split_once(',').ok_or(AndroidError::InvalidBounds)?;
    let (right, bottom) = second.split_once(',').ok_or(AndroidError::InvalidBounds)?;
    let number = |s: &str| s.parse::<u32>().map_err(|_| AndroidError::InvalidBounds);
    let r = Rect {
        left: number(left)?,
        top: number(top)?,
        right: number(right)?,
        bottom: number(bottom)?,
    };
    if r.left > r.right || r.top > r.bottom {
        return Err(AndroidError::InvalidBounds);
    }
    Ok(r)
}
/// Parse bounded Android `<hierarchy>` XML into flattened nodes; DTDs are rejected.
///
/// # Errors
/// XML exceeds limits, is malformed, contains a DTD or has invalid node bounds.
pub fn parse_accessibility_xml(xml: &str) -> Result<Vec<AccessibilityNode>, AndroidError> {
    if xml.len() > MAX_XML_BYTES {
        return Err(AndroidError::XmlTooLarge);
    }
    let doc = Document::parse(xml).map_err(|_| AndroidError::InvalidXml)?;
    if !doc.root_element().has_tag_name("hierarchy") {
        return Err(AndroidError::InvalidXml);
    }
    let mut result = Vec::new();
    for node in doc.descendants().filter(|n| n.has_tag_name("node")) {
        if result.len() >= MAX_XML_ELEMENTS {
            return Err(AndroidError::TooManyNodes);
        }
        let bounds = node.attribute("bounds").map(parse_rect).transpose()?;
        result.push(AccessibilityNode {
            element_index: result.len(),
            text: node.attribute("text").unwrap_or_default().into(),
            content_description: node.attribute("content-desc").unwrap_or_default().into(),
            resource_id: node.attribute("resource-id").unwrap_or_default().into(),
            class_name: node.attribute("class").unwrap_or_default().into(),
            bounds,
            enabled: parse_bool(node.attribute("enabled")),
            clickable: parse_bool(node.attribute("clickable")),
        });
    }
    Ok(result)
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OcrBoundingBox {
    pub text: String,
    pub bounds: Rect,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScreenObservation {
    pub observation_id: String,
    pub size: DeviceSize,
    pub backend: AndroidHierarchyBackend,
    pub nodes: Vec<AccessibilityNode>,
    pub ocr: Vec<OcrBoundingBox>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NodeSelector {
    ResourceId(String),
    Text(String),
    ContentDescription(String),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TargetHints {
    pub observation_id: String,
    pub element_index: Option<usize>,
    pub accessibility: Option<NodeSelector>,
    pub ocr_text: Option<String>,
    pub visual: Option<(u16, u16)>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroundingSource {
    ElementIndex,
    AccessibilityNode,
    OcrBoundingBox,
    NormalizedVisualCoord,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocatedTarget {
    pub point: PixelPoint,
    pub source: GroundingSource,
}
pub struct MultimodalTargetLocator;
impl MultimodalTargetLocator {
    /// Index first; exact node selector, exact OCR text, then a visual coordinate.
    /// Ambiguous/invalid candidates and stale observations fail closed; only a
    /// not-found node/OCR match falls through. Visual fallback is not verified.
    ///
    /// # Errors
    /// Invalid/stale observations, malformed or ambiguous candidates, or no match.
    pub fn locate(
        observation: &ScreenObservation,
        hints: &TargetHints,
    ) -> Result<LocatedTarget, AndroidError> {
        if observation.observation_id.is_empty()
            || observation.observation_id != hints.observation_id
        {
            return Err(AndroidError::StaleObservation);
        }
        if observation.size.width == 0 || observation.size.height == 0 {
            return Err(AndroidError::InvalidDimensions);
        }
        if let Some(i) = hints.element_index {
            let node = observation
                .nodes
                .get(i)
                .ok_or(AndroidError::IndexOutOfRange)?;
            if node.element_index != i {
                return Err(AndroidError::IndexOutOfRange);
            }
            return located(
                node.bounds.ok_or(AndroidError::InvalidBounds)?,
                observation.size,
                GroundingSource::ElementIndex,
            );
        }
        if let Some(selector) = &hints.accessibility {
            let needle = match selector {
                NodeSelector::ResourceId(s)
                | NodeSelector::Text(s)
                | NodeSelector::ContentDescription(s) => s,
            };
            if needle.trim().is_empty() {
                return Err(AndroidError::InvalidSelector);
            }
            let mut matches = observation.nodes.iter().filter(|node| match selector {
                NodeSelector::ResourceId(s) => node.resource_id == *s,
                NodeSelector::Text(s) => node.text == *s,
                NodeSelector::ContentDescription(s) => node.content_description == *s,
            });
            if let Some(node) = matches.next() {
                if matches.next().is_some() {
                    return Err(AndroidError::AmbiguousTarget);
                }
                return located(
                    node.bounds.ok_or(AndroidError::InvalidBounds)?,
                    observation.size,
                    GroundingSource::AccessibilityNode,
                );
            }
        }
        if let Some(text) = &hints.ocr_text {
            if text.trim().is_empty() {
                return Err(AndroidError::InvalidSelector);
            }
            let mut matches = observation.ocr.iter().filter(|item| item.text == *text);
            if let Some(item) = matches.next() {
                if matches.next().is_some() {
                    return Err(AndroidError::AmbiguousTarget);
                }
                return located(
                    item.bounds,
                    observation.size,
                    GroundingSource::OcrBoundingBox,
                );
            }
        }
        if let Some((x, y)) = hints.visual {
            return Ok(LocatedTarget {
                point: normalized_to_pixel(x, y, observation.size)?,
                source: GroundingSource::NormalizedVisualCoord,
            });
        }
        Err(AndroidError::MissingTarget)
    }
}
fn located(
    r: Rect,
    size: DeviceSize,
    source: GroundingSource,
) -> Result<LocatedTarget, AndroidError> {
    Ok(LocatedTarget {
        point: r.center(size)?,
        source,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SourceError;
/// The host provides the live helper, device-status probe and `UIAutomator2` bridge.
pub trait HierarchySource {
    /// # Errors
    /// Helper transport, timeout, or device failure.
    fn helper_xml(&mut self) -> Result<String, SourceError>;
    /// # Errors
    /// Cannot establish whether the selected device is online and authorized.
    fn device_online(&mut self) -> Result<bool, SourceError>;
    /// # Errors
    /// Fallback transport, timeout, or device failure.
    fn uiautomator2_xml(&mut self) -> Result<String, SourceError>;
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimelineKind {
    HelperFailed,
    DeviceOffline,
    DeviceStatusUnknown,
    FallbackStarted,
    FallbackFailed,
    BackendServed,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimelineEvent {
    pub step: u64,
    pub kind: TimelineKind,
    pub backend: Option<AndroidHierarchyBackend>,
}
/// Per-session fallback coordinator with an in-memory task timeline.
#[derive(Default)]
pub struct HierarchyFallback {
    timeline: Vec<TimelineEvent>,
    last_step: Option<u64>,
}
impl HierarchyFallback {
    #[must_use]
    pub fn timeline(&self) -> &[TimelineEvent] {
        &self.timeline
    }
    fn log(&mut self, step: u64, kind: TimelineKind, backend: Option<AndroidHierarchyBackend>) {
        self.timeline.push(TimelineEvent {
            step,
            kind,
            backend,
        });
    }
    /// Prefer helper per call; on helper failure or invalid XML, probe online status,
    /// record fallback, and use `UIAutomator2` only when explicitly online.
    ///
    /// # Errors
    /// Empty observation ID, invalid size/order, offline/unknown device, or fallback failure.
    pub fn observe<S: HierarchySource>(
        &mut self,
        source: &mut S,
        step: u64,
        observation_id: &str,
        size: DeviceSize,
    ) -> Result<ScreenObservation, AndroidError> {
        if observation_id.is_empty() || self.last_step.is_some_and(|last| step < last) {
            return Err(AndroidError::StaleObservation);
        }
        if size.width == 0 || size.height == 0 {
            return Err(AndroidError::InvalidDimensions);
        }
        self.last_step = Some(step);
        if let Ok(xml) = source.helper_xml()
            && let Ok(nodes) = parse_accessibility_xml(&xml)
        {
            self.log(
                step,
                TimelineKind::BackendServed,
                Some(AndroidHierarchyBackend::AccessibilityHelper),
            );
            return Ok(ScreenObservation {
                observation_id: observation_id.into(),
                size,
                backend: AndroidHierarchyBackend::AccessibilityHelper,
                nodes,
                ocr: vec![],
            });
        }
        self.log(
            step,
            TimelineKind::HelperFailed,
            Some(AndroidHierarchyBackend::AccessibilityHelper),
        );
        match source.device_online() {
            Ok(true) => {}
            Ok(false) => {
                self.log(step, TimelineKind::DeviceOffline, None);
                return Err(AndroidError::DeviceOffline);
            }
            Err(_) => {
                self.log(step, TimelineKind::DeviceStatusUnknown, None);
                return Err(AndroidError::DeviceStatusUnknown);
            }
        }
        self.log(
            step,
            TimelineKind::FallbackStarted,
            Some(AndroidHierarchyBackend::UiAutomator2Fallback),
        );
        let nodes = source
            .uiautomator2_xml()
            .ok()
            .and_then(|xml| parse_accessibility_xml(&xml).ok());
        let Some(nodes) = nodes else {
            self.log(
                step,
                TimelineKind::FallbackFailed,
                Some(AndroidHierarchyBackend::UiAutomator2Fallback),
            );
            return Err(AndroidError::FallbackFailed);
        };
        self.log(
            step,
            TimelineKind::BackendServed,
            Some(AndroidHierarchyBackend::UiAutomator2Fallback),
        );
        Ok(ScreenObservation {
            observation_id: observation_id.into(),
            size,
            backend: AndroidHierarchyBackend::UiAutomator2Fallback,
            nodes,
            ocr: vec![],
        })
    }
}

/// Arguments for a trusted `adb` executable, to pass directly to process argv.
/// Never render into a host shell command; Android's remote shell also sees only
/// fixed tokens, validated numeric fields and a tightly restricted text alphabet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AdbCommand {
    args: Vec<String>,
}
impl AdbCommand {
    #[must_use]
    pub fn args(&self) -> &[String] {
        &self.args
    }
}
#[derive(Clone, Debug)]
pub struct SafeAdbCommandBuilder {
    serial: String,
    size: DeviceSize,
}
impl SafeAdbCommandBuilder {
    /// # Errors
    /// Invalid device serial or dimensions.
    pub fn new(serial: &str, size: DeviceSize) -> Result<Self, AndroidError> {
        if size.width == 0 || size.height == 0 {
            return Err(AndroidError::InvalidDimensions);
        }
        if serial.is_empty()
            || serial.len() > MAX_SERIAL_BYTES
            || !serial.as_bytes()[0].is_ascii_alphanumeric()
            || !serial
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b':' | b'_' | b'-'))
        {
            return Err(AndroidError::InvalidSerial);
        }
        Ok(Self {
            serial: serial.into(),
            size,
        })
    }
    fn command(&self, parts: &[String]) -> AdbCommand {
        let mut args = vec!["-s".into(), self.serial.clone()];
        args.extend_from_slice(parts);
        AdbCommand { args }
    }
    fn valid_point(&self, p: PixelPoint) -> Result<(), AndroidError> {
        if p.x >= self.size.width || p.y >= self.size.height {
            Err(AndroidError::InvalidCoordinate)
        } else {
            Ok(())
        }
    }
    /// # Errors
    /// Point lies outside the selected display.
    pub fn tap(&self, p: PixelPoint) -> Result<AdbCommand, AndroidError> {
        self.valid_point(p)?;
        Ok(self.command(&[
            "shell".into(),
            "input".into(),
            "tap".into(),
            p.x.to_string(),
            p.y.to_string(),
        ]))
    }
    /// # Errors
    /// Point outside display or duration outside 1..=10000 ms.
    pub fn swipe(
        &self,
        from: PixelPoint,
        to: PixelPoint,
        duration_ms: u32,
    ) -> Result<AdbCommand, AndroidError> {
        self.valid_point(from)?;
        self.valid_point(to)?;
        if !(1..=10_000).contains(&duration_ms) {
            return Err(AndroidError::InvalidDuration);
        }
        Ok(self.command(&[
            "shell".into(),
            "input".into(),
            "swipe".into(),
            from.x.to_string(),
            from.y.to_string(),
            to.x.to_string(),
            to.y.to_string(),
            duration_ms.to_string(),
        ]))
    }
    /// Strict ASCII allowlist; spaces become Android input's `%s` encoding.
    /// No raw percent, quotes, shell punctuation, non-ASCII or control characters.
    ///
    /// # Errors
    /// Empty, oversized, or non-allowlisted input text.
    pub fn input_text(&self, text: &str) -> Result<AdbCommand, AndroidError> {
        if text.is_empty()
            || text.len() > MAX_TEXT_BYTES
            || text.starts_with('-')
            || !text.bytes().all(|b| {
                b.is_ascii_alphanumeric()
                    || matches!(b, b' ' | b'.' | b'_' | b'-' | b'@' | b'+' | b',')
            })
        {
            return Err(AndroidError::InvalidInputText);
        }
        Ok(self.command(&[
            "shell".into(),
            "input".into(),
            "text".into(),
            text.replace(' ', "%s"),
        ]))
    }
    /// # Errors
    /// Key code is zero or outside the conservative 1..=1000 numeric bound.
    pub fn keyevent(&self, key_code: u16) -> Result<AdbCommand, AndroidError> {
        if !(1..=1000).contains(&key_code) {
            return Err(AndroidError::InvalidKey);
        }
        Ok(self.command(&[
            "shell".into(),
            "input".into(),
            "keyevent".into(),
            key_code.to_string(),
        ]))
    }
    /// Binary output must be captured as bytes, never passed through a shell.
    #[must_use]
    pub fn screencap(&self) -> AdbCommand {
        self.command(&["exec-out".into(), "screencap".into(), "-p".into()])
    }
    /// # Errors
    /// Tail line count is outside 1..=10000.
    pub fn logcat_tail(&self, lines: u16) -> Result<AdbCommand, AndroidError> {
        if !(1..=10_000).contains(&lines) {
            return Err(AndroidError::InvalidLogCount);
        }
        Ok(self.command(&["logcat".into(), "-d".into(), "-t".into(), lines.to_string()]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const XML: &str = r#"<?xml version="1.0"?><hierarchy rotation="0"><node index="0" text="Hello &amp; world" resource-id="app:id/title" class="android.widget.TextView" bounds="[0,10][200,110]" enabled="true"><node index="0" text="Submit" content-desc="Send" bounds="[100,200][300,400]" enabled="true" clickable="true"/></node></hierarchy>"#;
    fn size() -> DeviceSize {
        DeviceSize::new(1080, 2340).unwrap()
    }
    fn observation() -> ScreenObservation {
        ScreenObservation {
            observation_id: "snapshot-7".into(),
            size: size(),
            backend: AndroidHierarchyBackend::AccessibilityHelper,
            nodes: parse_accessibility_xml(XML).unwrap(),
            ocr: vec![OcrBoundingBox {
                text: "OCR".into(),
                bounds: Rect {
                    left: 10,
                    top: 20,
                    right: 110,
                    bottom: 120,
                },
            }],
        }
    }
    fn hints() -> TargetHints {
        TargetHints {
            observation_id: "snapshot-7".into(),
            element_index: None,
            accessibility: None,
            ocr_text: None,
            visual: None,
        }
    }
    #[test]
    fn parses_realistic_xml_escapes_nested_nodes_and_indices() {
        let nodes = parse_accessibility_xml(XML).unwrap();
        assert_eq!(nodes.len(), 2);
        assert_eq!(nodes[0].text, "Hello & world");
        assert_eq!(nodes[1].element_index, 1);
        assert_eq!(nodes[1].content_description, "Send");
        assert_eq!(
            nodes[1].bounds,
            Some(Rect {
                left: 100,
                top: 200,
                right: 300,
                bottom: 400
            })
        );
        assert_eq!(nodes[1].clickable, Some(true));
    }
    #[test]
    fn xml_rejects_dtd_malformed_bounds_and_oversize() {
        assert_eq!(
            parse_accessibility_xml(
                "<!DOCTYPE hierarchy [<!ENTITY x SYSTEM 'file:///etc/passwd'>]><hierarchy><node text='&x;'/></hierarchy>"
            ),
            Err(AndroidError::InvalidXml)
        );
        assert!(
            parse_accessibility_xml("<hierarchy><node bounds='[1,2][3]'/></hierarchy>").is_err()
        );
        assert_eq!(
            parse_accessibility_xml(&"x".repeat(MAX_XML_BYTES + 1)),
            Err(AndroidError::XmlTooLarge)
        );
        let xml = "<hierarchy><node bounds='[0,0][0,0]'/></hierarchy>";
        assert_eq!(parse_accessibility_xml(xml).unwrap().len(), 1);
    }
    struct FakeSource {
        helper: Result<String, SourceError>,
        online: Result<bool, SourceError>,
        fallback: Result<String, SourceError>,
        helper_calls: usize,
        fallback_calls: usize,
    }
    impl HierarchySource for FakeSource {
        fn helper_xml(&mut self) -> Result<String, SourceError> {
            self.helper_calls += 1;
            self.helper.clone()
        }
        fn device_online(&mut self) -> Result<bool, SourceError> {
            self.online
        }
        fn uiautomator2_xml(&mut self) -> Result<String, SourceError> {
            self.fallback_calls += 1;
            self.fallback.clone()
        }
    }
    fn source() -> FakeSource {
        FakeSource {
            helper: Ok(XML.into()),
            online: Ok(true),
            fallback: Ok(XML.into()),
            helper_calls: 0,
            fallback_calls: 0,
        }
    }
    #[test]
    fn mid_task_helper_failure_triggers_logged_fallback() {
        let mut src = source();
        let mut manager = HierarchyFallback::default();
        assert_eq!(
            manager.observe(&mut src, 1, "s1", size()).unwrap().backend,
            AndroidHierarchyBackend::AccessibilityHelper
        );
        src.helper = Err(SourceError);
        let o = manager.observe(&mut src, 2, "s2", size()).unwrap();
        assert_eq!(o.backend, AndroidHierarchyBackend::UiAutomator2Fallback);
        assert_eq!(src.fallback_calls, 1);
        assert_eq!(
            manager
                .timeline()
                .iter()
                .map(|e| e.kind)
                .collect::<Vec<_>>(),
            vec![
                TimelineKind::BackendServed,
                TimelineKind::HelperFailed,
                TimelineKind::FallbackStarted,
                TimelineKind::BackendServed
            ]
        );
        assert_eq!(manager.timeline()[2].step, 2);
        src.helper = Ok(XML.into());
        assert_eq!(
            manager.observe(&mut src, 3, "s3", size()).unwrap().backend,
            AndroidHierarchyBackend::AccessibilityHelper
        );
    }
    #[test]
    fn no_fallback_when_device_offline_or_status_unknown() {
        let mut src = source();
        src.helper = Err(SourceError);
        src.online = Ok(false);
        let mut m = HierarchyFallback::default();
        assert_eq!(
            m.observe(&mut src, 1, "s1", size()),
            Err(AndroidError::DeviceOffline)
        );
        assert_eq!(src.fallback_calls, 0);
        assert_eq!(
            m.timeline().last().unwrap().kind,
            TimelineKind::DeviceOffline
        );
        src.online = Err(SourceError);
        assert_eq!(
            m.observe(&mut src, 2, "s2", size()),
            Err(AndroidError::DeviceStatusUnknown)
        );
        assert_eq!(src.fallback_calls, 0);
    }
    #[test]
    fn bad_fallback_xml_is_logged_and_fails_closed() {
        let mut src = source();
        src.helper = Err(SourceError);
        src.fallback = Ok("not xml".into());
        let mut m = HierarchyFallback::default();
        assert_eq!(
            m.observe(&mut src, 1, "s1", size()),
            Err(AndroidError::FallbackFailed)
        );
        assert_eq!(
            m.timeline().last().unwrap().kind,
            TimelineKind::FallbackFailed
        );
    }
    #[test]
    fn coordinates_scale_s23_fe_and_clamp_upper_edge() {
        assert_eq!(
            normalized_to_pixel(0, 0, size()),
            Ok(PixelPoint { x: 0, y: 0 })
        );
        assert_eq!(
            normalized_to_pixel(500, 500, size()),
            Ok(PixelPoint { x: 540, y: 1170 })
        );
        assert_eq!(
            normalized_to_pixel(1000, 1000, size()),
            Ok(PixelPoint { x: 1079, y: 2339 })
        );
        assert_eq!(
            normalized_to_pixel(1001, 0, size()),
            Err(AndroidError::InvalidCoordinate)
        );
    }
    #[test]
    fn locator_index_beats_other_tiers_and_is_snapshot_scoped() {
        let o = observation();
        let mut h = hints();
        h.element_index = Some(1);
        h.accessibility = Some(NodeSelector::Text("Hello & world".into()));
        h.visual = Some((0, 0));
        assert_eq!(
            MultimodalTargetLocator::locate(&o, &h),
            Ok(LocatedTarget {
                point: PixelPoint { x: 200, y: 300 },
                source: GroundingSource::ElementIndex
            })
        );
        h.observation_id = "stale".into();
        assert_eq!(
            MultimodalTargetLocator::locate(&o, &h),
            Err(AndroidError::StaleObservation)
        );
        h.observation_id = "snapshot-7".into();
        h.element_index = Some(99);
        assert_eq!(
            MultimodalTargetLocator::locate(&o, &h),
            Err(AndroidError::IndexOutOfRange)
        );
    }
    #[test]
    fn locator_node_then_ocr_then_visual() {
        let o = observation();
        let mut h = hints();
        h.accessibility = Some(NodeSelector::ResourceId("app:id/title".into()));
        h.ocr_text = Some("OCR".into());
        h.visual = Some((1000, 1000));
        assert_eq!(
            MultimodalTargetLocator::locate(&o, &h).unwrap().source,
            GroundingSource::AccessibilityNode
        );
        h.accessibility = Some(NodeSelector::Text("not present".into()));
        assert_eq!(
            MultimodalTargetLocator::locate(&o, &h),
            Ok(LocatedTarget {
                point: PixelPoint { x: 60, y: 70 },
                source: GroundingSource::OcrBoundingBox
            })
        );
        h.ocr_text = Some("absent".into());
        assert_eq!(
            MultimodalTargetLocator::locate(&o, &h),
            Ok(LocatedTarget {
                point: PixelPoint { x: 1079, y: 2339 },
                source: GroundingSource::NormalizedVisualCoord
            })
        );
    }
    #[test]
    fn ambiguity_and_out_of_bounds_do_not_fall_through() {
        let mut o = observation();
        o.nodes[1].text = o.nodes[0].text.clone();
        let mut h = hints();
        h.accessibility = Some(NodeSelector::Text(o.nodes[0].text.clone()));
        h.visual = Some((500, 500));
        assert_eq!(
            MultimodalTargetLocator::locate(&o, &h),
            Err(AndroidError::AmbiguousTarget)
        );
        h.accessibility = None;
        h.ocr_text = Some("OCR".into());
        o.ocr[0].bounds.right = 1081;
        assert_eq!(
            MultimodalTargetLocator::locate(&o, &h),
            Err(AndroidError::InvalidBounds)
        );
    }
    fn builder() -> SafeAdbCommandBuilder {
        SafeAdbCommandBuilder::new("emulator-5554", size()).unwrap()
    }
    #[test]
    fn adb_tap_swipe_projection_and_screenshot_are_argv() {
        let b = builder();
        assert_eq!(
            b.tap(PixelPoint { x: 540, y: 1170 }).unwrap().args(),
            [
                "-s",
                "emulator-5554",
                "shell",
                "input",
                "tap",
                "540",
                "1170"
            ]
        );
        assert_eq!(
            b.swipe(
                PixelPoint { x: 0, y: 0 },
                PixelPoint { x: 1079, y: 2339 },
                100
            )
            .unwrap()
            .args(),
            [
                "-s",
                "emulator-5554",
                "shell",
                "input",
                "swipe",
                "0",
                "0",
                "1079",
                "2339",
                "100"
            ]
        );
        assert_eq!(
            b.screencap().args(),
            ["-s", "emulator-5554", "exec-out", "screencap", "-p"]
        );
        assert_eq!(
            b.tap(PixelPoint { x: 1080, y: 0 }),
            Err(AndroidError::InvalidCoordinate)
        );
    }
    #[test]
    fn input_metacharacters_are_rejected_at_both_shell_boundaries() {
        let b = builder();
        for input in [
            "a;b", "a|b", "a&b", "`id`", "$(id)", "${HOME}", "a>b", "a<b", "a\\b", "a'b", "a\"b",
            "a\nb", "a%b", "-x", "é",
        ] {
            assert_eq!(
                b.input_text(input),
                Err(AndroidError::InvalidInputText),
                "input={input:?}"
            );
        }
        for serial in ["-s", "a;rm", "a|b", "a&b", "$(id)", "a\nb"] {
            assert!(matches!(
                SafeAdbCommandBuilder::new(serial, size()),
                Err(AndroidError::InvalidSerial)
            ));
        }
    }
    #[test]
    fn text_encoding_keyevent_logcat_and_limits_are_deterministic() {
        let b = builder();
        assert_eq!(
            b.input_text("Hi there+1").unwrap().args(),
            [
                "-s",
                "emulator-5554",
                "shell",
                "input",
                "text",
                "Hi%sthere+1"
            ]
        );
        assert_eq!(
            b.keyevent(3).unwrap().args(),
            ["-s", "emulator-5554", "shell", "input", "keyevent", "3"]
        );
        assert_eq!(b.keyevent(0), Err(AndroidError::InvalidKey));
        assert_eq!(
            b.logcat_tail(200).unwrap().args(),
            ["-s", "emulator-5554", "logcat", "-d", "-t", "200"]
        );
        assert_eq!(b.logcat_tail(0), Err(AndroidError::InvalidLogCount));
        assert_eq!(
            b.swipe(PixelPoint { x: 0, y: 0 }, PixelPoint { x: 1, y: 1 }, 0),
            Err(AndroidError::InvalidDuration)
        );
    }
    #[test]
    fn rejects_stale_steps_and_invalid_dimensions_before_source_call() {
        let mut s = source();
        let mut m = HierarchyFallback::default();
        m.observe(&mut s, 2, "s", size()).unwrap();
        assert_eq!(
            m.observe(&mut s, 1, "s2", size()),
            Err(AndroidError::StaleObservation)
        );
        assert_eq!(s.helper_calls, 1);
        assert_eq!(
            DeviceSize::new(0, 2340),
            Err(AndroidError::InvalidDimensions)
        );
        assert_eq!(
            normalized_to_pixel(
                0,
                0,
                DeviceSize {
                    width: 0,
                    height: 1
                }
            ),
            Err(AndroidError::InvalidDimensions)
        );
    }
    #[test]
    fn malformed_helper_falls_back_and_ocr_ambiguity_blocks() {
        let mut src = source();
        src.helper = Ok("broken".into());
        let mut m = HierarchyFallback::default();
        assert_eq!(
            m.observe(&mut src, 1, "s", size()).unwrap().backend,
            AndroidHierarchyBackend::UiAutomator2Fallback
        );
        let mut o = observation();
        o.ocr.push(o.ocr[0].clone());
        let mut h = hints();
        h.ocr_text = Some("OCR".into());
        h.visual = Some((1, 1));
        assert_eq!(
            MultimodalTargetLocator::locate(&o, &h),
            Err(AndroidError::AmbiguousTarget)
        );
    }
}
