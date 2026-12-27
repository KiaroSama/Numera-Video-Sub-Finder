use crate::{Paths, Result, fail, models, providers};
use image::RgbImage;
use ndarray::ArrayViewD;
use nvsf_core::Recognition;
use ort::{environment::Environment, session::Session, value::TensorRef};

pub type InferenceObserver<'a> = dyn FnMut(&str, &[usize], &[f32]) -> Result<()> + 'a;

pub struct Ocr {
    _environment: Environment,
    detector: Session,
    recognizer: Option<Session>,
    tesseract: Option<crate::tesseract::Tesseract>,
    dictionary: Vec<String>,
    language: String,
    pub provider: String,
    _runtime: libloading::Library,
    profile_root: Option<std::path::PathBuf>,
}

impl Ocr {
    pub fn new(
        paths: &Paths,
        language: &str,
        device: &str,
        threads: usize,
        required: bool,
    ) -> Result<Self> {
        Self::new_inner(paths, language, device, threads, required, None)
    }

    /// Profiles the same ordinary sessions into a new, absolute caller-owned directory.
    /// Use a separate process for each native runtime variant; the environment is process-global.
    pub fn new_profiled(
        paths: &Paths,
        language: &str,
        device: &str,
        threads: usize,
        required: bool,
        profile_directory: &std::path::Path,
    ) -> Result<Self> {
        let root = providers::profiles::reserve(profile_directory)?;
        Self::new_inner(paths, language, device, threads, required, Some(root))
    }

    fn new_inner(
        paths: &Paths,
        language: &str,
        device: &str,
        threads: usize,
        required: bool,
        profile_root: Option<std::path::PathBuf>,
    ) -> Result<Self> {
        let detector_metadata =
            crate::model_contract::validate_metadata("det", models::metadata("det")?)?;
        let id = if language == "ja-specialist" {
            Some("ja-specialist")
        } else {
            nvsf_core::languages::find(language)
                .ok_or_else(|| fail("Choose a language from the official catalog"))?;
            nvsf_core::languages::paddle_model(language)
        };
        let recognizer_metadata = id
            .map(|id| crate::model_contract::validate_metadata(id, models::metadata(id)?))
            .transpose()?;
        if id.is_none() && required {
            return Err(crate::AppError::Provider(
                "This language uses Tesseract CPU recognition; required acceleration cannot be met"
                    .into(),
            ));
        }
        crate::gpu_paths::init();
        let runtime = paths.runtime(crate::runtimes::ONNX_LIBRARY)?;
        let library = paths.library(crate::runtimes::ONNX_LIBRARY)?;
        static ENV: std::sync::OnceLock<Environment> = std::sync::OnceLock::new();
        static INIT: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let guard = INIT
            .lock()
            .map_err(|_| fail("Inference initialization lock failed"))?;
        let env = if let Some(env) = ENV.get() {
            env.clone()
        } else {
            let env = ort::init_from(runtime)
                .map_err(|e| fail(e.to_string()))?
                .with_telemetry(false)
                .with_name("nvsf")
                .build()
                .map_err(|e| fail(e.to_string()))?;
            ENV.set(env.clone())
                .map_err(|_| fail("Inference environment already initialized"))?;
            env
        };
        drop(guard);
        let det = models::verify(paths, "det")?;
        let detector_profile = profile_root.as_ref().map(|root| root.join("detector"));
        let (detector, provider) = providers::session_profiled(
            &env,
            &det,
            device,
            threads,
            required,
            detector_profile.as_deref(),
        )?;
        crate::session_contract::validate(&detector, detector_metadata.classes)?;
        let mut dictionary = Vec::new();
        let (recognizer, tesseract) = if let Some(id) = id {
            let rec = models::verify(paths, id)?;
            let recognizer_profile = profile_root.as_ref().map(|root| root.join("recognizer"));
            let (recognizer, actual) = providers::session_profiled(
                &env,
                &rec,
                &provider,
                threads,
                required,
                recognizer_profile.as_deref(),
            )?;
            if actual != provider {
                return Err(fail("Detection and recognition provider mismatch"));
            }
            let metadata =
                recognizer_metadata.ok_or_else(|| fail("Missing recognition metadata contract"))?;
            crate::session_contract::validate(&recognizer, metadata.classes)?;
            dictionary = metadata.dictionary;
            (Some(recognizer), None)
        } else {
            (
                None,
                Some(crate::tesseract::Tesseract::new(paths, language)?),
            )
        };
        let provider = if tesseract.is_some() {
            format!(
                "detector={provider};recognizer=tesseract-cpu (no admitted accelerator recognizer for this language)"
            )
        } else {
            provider
        };
        Ok(Self {
            _environment: env,
            _runtime: library,
            detector,
            recognizer,
            tesseract,
            dictionary,
            language: language.into(),
            provider,
            profile_root,
        })
    }

    /// Flushes both native profiles before returning their confined paths; registration is not placement.
    pub fn finish_profiles(mut self) -> Result<providers::profiles::ProfileFiles> {
        let root = self
            .profile_root
            .take()
            .ok_or_else(|| fail("OCR sessions were not created with profiling"))?;
        let detector = self
            .detector
            .end_profiling()
            .map_err(|e| fail(e.to_string()));
        // Flush the recognizer even when ending detector profiling failed.
        let recognizer = match self.recognizer.as_mut() {
            Some(session) => session.end_profiling().map_err(|e| fail(e.to_string())),
            None => Err(fail(
                "A profiled ONNX recognizer is required for two-stage evidence",
            )),
        };
        Ok(providers::profiles::ProfileFiles {
            detector: providers::profiles::profile_path(&root, &detector?)?,
            recognizer: providers::profiles::profile_path(&root, &recognizer?)?,
            runtime_build: ort::info().to_string(),
        })
    }

    /// Replays a captured tensor without changing the ordinary sessions or OCR policy.
    pub fn replay_observed(
        &self,
        paths: &Paths,
        model: &str,
        input: (&[usize], &[f32]),
        disable_optimizations: bool,
        profile: &std::path::Path,
        observer: &mut InferenceObserver<'_>,
    ) -> Result<(String, String)> {
        let (shape, values) = input;
        if !matches!(model, "det" | "en-ja")
            || shape.len() != 4
            || shape[0] != 1
            || shape[1] != 3
            || shape.contains(&0)
            || shape.iter().try_fold(1usize, |n, &d| n.checked_mul(d)) != Some(values.len())
            || values.len() > 8_000_000
            || values.iter().any(|v| !v.is_finite())
        {
            return Err(fail("Invalid bounded replay tensor/model"));
        }
        let metadata = crate::model_contract::validate_metadata(model, models::metadata(model)?)?;
        let mut builder =
            providers::cpu(Session::builder(&self._environment).map_err(|e| fail(e.to_string()))?)?
                .with_intra_threads(2)
                .map_err(|e| fail(e.to_string()))?
                .with_profiling(profile)
                .map_err(|e| fail(e.to_string()))?;
        if disable_optimizations {
            builder = builder
                .with_optimization_level(ort::session::builder::GraphOptimizationLevel::Disable)
                .map_err(|e| fail(e.to_string()))?;
        }
        let mut session = builder
            .commit_from_file(models::verify(paths, model)?)
            .map_err(|e| fail(e.to_string()))?;
        crate::session_contract::validate(&session, metadata.classes)?;
        {
            let outputs = session
                .run(ort::inputs![
                    TensorRef::from_array_view((shape, values)).map_err(|e| fail(e.to_string()))?
                ])
                .map_err(|e| fail(e.to_string()))?;
            let output = outputs[0]
                .try_extract_tensor::<f32>()
                .map_err(|e| fail(e.to_string()))?;
            let dimensions = output
                .0
                .iter()
                .map(|&v| usize::try_from(v))
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(|_| fail("Invalid replay output dimensions"))?;
            observer(
                if model == "det" {
                    "detector-output"
                } else {
                    "recognizer-output"
                },
                &dimensions,
                output.1,
            )?;
        }
        let profile = session.end_profiling().map_err(|e| fail(e.to_string()))?;
        Ok((profile, ort::info().to_string()))
    }

    pub fn detect(&mut self, image: &RgbImage) -> Result<Vec<(u32, u32, u32, u32)>> {
        self.detect_inner(image, None)
    }

    /// Observes actual borrowed tensors synchronously; ordinary extraction records no pixels.
    pub fn detect_observed(
        &mut self,
        image: &RgbImage,
        observer: &mut InferenceObserver<'_>,
    ) -> Result<Vec<(u32, u32, u32, u32)>> {
        self.detect_inner(image, Some(observer))
    }

    fn detect_inner(
        &mut self,
        image: &RgbImage,
        mut observer: Option<&mut InferenceObserver<'_>>,
    ) -> Result<Vec<(u32, u32, u32, u32)>> {
        let input = crate::preprocessing::detector(image)?;
        if let Some(observe) = observer.as_deref_mut() {
            observe(
                "detector-input",
                input.shape(),
                input
                    .as_slice()
                    .ok_or_else(|| fail("Noncontiguous detector input"))?,
            )?;
        }
        let outputs = self
            .detector
            .run(ort::inputs![
                TensorRef::from_array_view(&input).map_err(|e| fail(e.to_string()))?
            ])
            .map_err(|e| fail(e.to_string()))?;
        let output = outputs[0]
            .try_extract_array::<f32>()
            .map_err(|e| fail(e.to_string()))?;
        let shape = output.shape();
        if shape.len() != 4 || shape[0] != 1 || shape[1] != 1 {
            return Err(fail("Unexpected detector tensor shape"));
        }
        if let Some(observe) = observer {
            observe(
                "detector-output",
                shape,
                output
                    .as_slice()
                    .ok_or_else(|| fail("Noncontiguous detector output"))?,
            )?;
        }
        let (width, height) = (shape[3], shape[2]);
        crate::preprocessing::detected_regions(output, width, height, image.width(), image.height())
    }

    pub fn recognize(&mut self, crop: &RgbImage) -> Result<Recognition> {
        self.recognize_inner(crop, None)
    }

    /// Batch multiple line crops into one ORT session dispatch when the recognizer
    /// accepts dynamic batch dimensions; falls back transparently to single-crop
    /// inference on shape mismatch or Tesseract CPU mode.
    pub fn recognize_batch(&mut self, crops: &[RgbImage]) -> Result<Vec<Recognition>> {
        if crops.is_empty() {
            return Ok(Vec::new());
        }
        if crops.len() == 1 || self.tesseract.is_some() {
            return crops.iter().map(|crop| self.recognize(crop)).collect();
        }
        let mut tensors = Vec::with_capacity(crops.len());
        let mut max_w = 0usize;
        let mut height = 0usize;
        for crop in crops {
            if crop.width() == 0 || crop.height() == 0 {
                return Err(fail("Empty recognition crop"));
            }
            let input = crate::preprocessing::recognition(crop)?;
            let shape = input.shape();
            if shape.len() != 4 || shape[0] != 1 || shape[1] != 3 {
                return crops.iter().map(|c| self.recognize(c)).collect();
            }
            height = shape[2];
            max_w = max_w.max(shape[3]);
            tensors.push(input);
        }
        if tensors.iter().any(|t| t.shape()[2] != height) {
            return crops.iter().map(|c| self.recognize(c)).collect();
        }
        let batch = tensors.len();
        let mut packed = ndarray::Array4::<f32>::zeros((batch, 3, height, max_w));
        for (i, t) in tensors.iter().enumerate() {
            let w = t.shape()[3];
            let view = t
                .view()
                .into_dimensionality::<ndarray::Ix4>()
                .map_err(|e| fail(e.to_string()))?;
            packed
                .slice_mut(ndarray::s![i, .., .., ..w])
                .assign(&view.slice(ndarray::s![0, .., .., ..w]));
        }
        let dyn_packed = packed.into_dyn();
        let batch_result: Result<Vec<Recognition>> = (|| {
            let outputs = self
                .recognizer
                .as_mut()
                .ok_or_else(|| fail("Recognition backend is not initialized"))?
                .run(ort::inputs![
                    TensorRef::from_array_view(&dyn_packed).map_err(|e| fail(e.to_string()))?
                ])
                .map_err(|e| fail(e.to_string()))?;
            let output = outputs[0]
                .try_extract_array::<f32>()
                .map_err(|e| fail(e.to_string()))?;
            let shape = output.shape();
            if shape.len() != 3 || shape[0] != batch || shape[2] != self.dictionary.len() {
                return Err(fail("Recognizer batch dimension unsupported"));
            }
            let is_fa = nvsf_core::languages::paddle_model(&self.language) == Some("fa");
            let mut results = Vec::with_capacity(batch);
            for i in 0..batch {
                let sample = output
                    .index_axis(ndarray::Axis(0), i)
                    .insert_axis(ndarray::Axis(0));
                let (text, confidence) = decode_ctc(sample, &self.dictionary)?;
                let text = if is_fa {
                    arabic_model_order(&text)
                } else {
                    text
                };
                results.push(Recognition {
                    text,
                    confidence: Some(confidence),
                    crop: None,
                });
            }
            Ok(results)
        })();
        match batch_result {
            Ok(results) => Ok(results),
            Err(_) => crops.iter().map(|crop| self.recognize(crop)).collect(),
        }
    }

    pub fn recognize_observed(
        &mut self,
        crop: &RgbImage,
        observer: &mut InferenceObserver<'_>,
    ) -> Result<Recognition> {
        self.recognize_inner(crop, Some(observer))
    }

    fn recognize_inner(
        &mut self,
        crop: &RgbImage,
        mut observer: Option<&mut InferenceObserver<'_>>,
    ) -> Result<Recognition> {
        if crop.width() == 0 || crop.height() == 0 {
            return Err(fail("Empty recognition crop"));
        }
        if let Some(tesseract) = &mut self.tesseract {
            let vertical = nvsf_core::languages::find(&self.language).is_some_and(|l| l.vertical);
            return tesseract.recognize(crop, vertical);
        }
        let input = crate::preprocessing::recognition(crop)?;
        if let Some(observe) = observer.as_deref_mut() {
            observe(
                "recognizer-input",
                input.shape(),
                input
                    .as_slice()
                    .ok_or_else(|| fail("Noncontiguous recognizer input"))?,
            )?;
        }
        let outputs = self
            .recognizer
            .as_mut()
            .ok_or_else(|| fail("Recognition backend is not initialized"))?
            .run(ort::inputs![
                TensorRef::from_array_view(&input).map_err(|e| fail(e.to_string()))?
            ])
            .map_err(|e| fail(e.to_string()))?;
        let output = outputs[0]
            .try_extract_array::<f32>()
            .map_err(|e| fail(e.to_string()))?;
        if let Some(observe) = observer {
            observe(
                "recognizer-output",
                output.shape(),
                output
                    .as_slice()
                    .ok_or_else(|| fail("Noncontiguous recognizer output"))?,
            )?;
        }
        let (text, confidence) = decode_ctc(output, &self.dictionary)?;
        let text = if nvsf_core::languages::paddle_model(&self.language) == Some("fa") {
            arabic_model_order(&text)
        } else {
            text
        };
        Ok(Recognition {
            text,
            confidence: Some(confidence),
            crop: None,
        })
    }
}

pub fn decode_ctc(output: ArrayViewD<'_, f32>, dictionary: &[String]) -> Result<(String, f32)> {
    let shape = output.shape();
    if shape.len() != 3 || shape[0] != 1 || shape[2] != dictionary.len() {
        return Err(fail(format!(
            "Recognition vocabulary mismatch: tensor={shape:?} dictionary={}",
            dictionary.len()
        )));
    }
    let mut text = String::new();
    let mut sum = 0.0;
    let mut count = 0;
    let mut previous = usize::MAX;
    for t in 0..shape[1] {
        let mut selected = 0;
        let mut score = f32::NEG_INFINITY;
        for c in 0..shape[2] {
            let v = output[[0, t, c]];
            if !v.is_finite() {
                return Err(fail("Nonfinite recognition score"));
            }
            if v > score {
                score = v;
                selected = c;
            }
        }
        if selected != 0 && selected != previous {
            text.push_str(&dictionary[selected]);
            sum += score;
            count += 1;
        }
        previous = selected;
    }
    Ok((text, if count > 0 { sum / count as f32 } else { 0.0 }))
}

fn arabic_model_order(text: &str) -> String {
    // This model decodes visual token order; reverse token groups, not stored logical Persian.
    let mut groups: Vec<String> = Vec::new();
    let mut latin = String::new();
    for c in text.chars() {
        if c.is_ascii_alphanumeric() || " :*./%+-".contains(c) {
            latin.push(c);
        } else {
            if !latin.is_empty() {
                groups.push(std::mem::take(&mut latin));
            }
            groups.push(c.to_string());
        }
    }
    if !latin.is_empty() {
        groups.push(latin);
    }
    groups.into_iter().rev().collect()
}
