use super::*;
use tauri::Manager;

#[test]
fn uniforms_bytes_and_defaults_match_layout() {
    let u = Uniforms {
        rect_center_half: [1.0, -2.0, 3.0, 4.0],
        xform: [0.5, 0.25, 1.5, 1.77],
        uv_xform: [0.0, 0.0, 1.0, 1.0],
    };
    let bytes = u.as_bytes();
    assert_eq!(bytes.len(), 48);
    assert_eq!(f32::from_le_bytes(bytes[0..4].try_into().unwrap()), 1.0);
    assert_eq!(f32::from_le_bytes(bytes[4..8].try_into().unwrap()), -2.0);
    assert_eq!(f32::from_le_bytes(bytes[44..48].try_into().unwrap()), 1.0);

    let inactive = WgpuStatus::inactive("test-reason");
    assert!(!inactive.active);
    assert_eq!(inactive.backend, "webview");
    assert_eq!(inactive.reason.as_deref(), Some("test-reason"));

    let vp = ViewportParams::default();
    assert!(!vp.visible);
    assert_eq!(vp.zoom, 1.0);

    let parsed: ViewportParams = serde_json::from_str(
        r#"{"x":10,"y":20,"width":640,"height":360,"window_width":1280,"window_height":720,"zoom":2,"pan_x":12,"pan_y":-8,"rotation_deg":90,"bg_r":0.1,"bg_g":0.2,"bg_b":0.3,"visible":true}"#,
    )
    .unwrap();
    assert_eq!(parsed.x, 10.0);
    assert!(parsed.visible);
}

#[test]
fn compute_uniforms_scissor_clear_and_validation_cover_bounds() {
    let wide = ViewportParams {
        x: 100.0,
        y: 50.0,
        width: 400.0,
        height: 400.0,
        window_width: 1000.0,
        window_height: 1000.0,
        zoom: 0.001,
        pan_x: 50.0,
        pan_y: -25.0,
        rotation_deg: 90.0,
        bg_r: -0.5,
        bg_g: 0.5,
        bg_b: 2.0,
        visible: true,
    };
    let u = compute_uniforms(&wide, (1920, 1080));
    assert!((u.xform[0]).abs() < 1e-5);
    assert!((u.xform[1] - 1.0).abs() < 1e-5);
    // Zoom clamped to 0.05 minimum
    assert!(u.rect_center_half[2] > 0.0 && u.rect_center_half[2] < 0.05);

    let tall = ViewportParams {
        zoom: 99.0,
        rotation_deg: 45.0,
        ..wide.clone()
    };
    let u2 = compute_uniforms(&tall, (1080, 1920));
    assert!(u2.rect_center_half[3] > 5.0);

    let zero_dims = compute_uniforms(
        &ViewportParams {
            window_width: 0.0,
            window_height: 0.0,
            width: 0.0,
            height: 0.0,
            ..ViewportParams::default()
        },
        (0, 0),
    );
    assert!(zero_dims.rect_center_half[0].is_finite());

    let c = clear_color(&wide);
    assert_eq!(c.r, 0.0);
    assert_eq!(c.g, 0.5);
    assert_eq!(c.b, 1.0);
    assert_eq!(c.a, 1.0);

    assert_eq!(
        compute_scissor(&wide, 1000, 1000),
        Some((100, 50, 400, 400))
    );
    assert_eq!(compute_scissor(&wide, 0, 1000), None);
    assert_eq!(compute_scissor(&wide, 1000, 0), None);
    assert_eq!(
        compute_scissor(
            &ViewportParams {
                visible: false,
                ..wide.clone()
            },
            1000,
            1000
        ),
        None
    );
    assert_eq!(
        compute_scissor(
            &ViewportParams {
                width: 1.0,
                ..wide.clone()
            },
            1000,
            1000
        ),
        None
    );
    assert_eq!(
        compute_scissor(
            &ViewportParams {
                x: -40.0,
                y: -10.0,
                width: 500.0,
                height: 500.0,
                ..wide
            },
            300,
            200
        ),
        Some((0, 0, 300, 200))
    );

    assert!(!validate_rgba(0, 4, &[]));
    assert!(!validate_rgba(4, 0, &[]));
    assert!(!validate_rgba(2, 2, &[0; 15]));
    assert!(!validate_rgba(2, 2, &[0; 17]));
    assert!(!validate_rgba(u32::MAX, u32::MAX, &[]));
    assert!(validate_rgba(2, 2, &[0; 16]));
}

#[test]
fn surface_selection_helpers_cover_fallbacks() {
    let backends = platform_backends();
    assert!(!backends.is_empty());

    assert_eq!(
        select_surface_format(&[
            wgpu::TextureFormat::Rgba8Unorm,
            wgpu::TextureFormat::Rgba8UnormSrgb,
            wgpu::TextureFormat::Bgra8UnormSrgb,
        ])
        .unwrap(),
        wgpu::TextureFormat::Rgba8UnormSrgb
    );
    assert_eq!(
        select_surface_format(&[wgpu::TextureFormat::Bgra8Unorm]).unwrap(),
        wgpu::TextureFormat::Bgra8Unorm
    );
    assert!(select_surface_format(&[]).is_err());

    assert_eq!(
        select_present_mode(&[wgpu::PresentMode::Fifo, wgpu::PresentMode::Mailbox]),
        wgpu::PresentMode::Mailbox
    );
    assert_eq!(
        select_present_mode(&[wgpu::PresentMode::Fifo]),
        wgpu::PresentMode::Fifo
    );

    assert_eq!(
        select_alpha_mode(&[wgpu::CompositeAlphaMode::PreMultiplied]),
        wgpu::CompositeAlphaMode::PreMultiplied
    );
    assert_eq!(select_alpha_mode(&[]), wgpu::CompositeAlphaMode::Opaque);
}

#[test]
fn disabled_stage_and_commands_behave_safely() {
    let stage = WgpuStage::disabled("unit-test");
    assert!(!stage.is_active());
    assert_eq!(stage.status().reason.as_deref(), Some("unit-test"));
    stage.resize(800, 600);
    stage.update_viewport(ViewportParams::default());
    assert!(!stage.present_rgba(2, 2, &[0; 16]));
    stage.clear_frame();
    assert!(!stage.status().has_frame);
    stage.shutdown();
    assert!(!stage.is_active());

    let app = tauri::test::mock_builder()
        .manage(WgpuStage::disabled("cmd-test"))
        .build(tauri::test::mock_context(tauri::test::noop_assets()))
        .unwrap();
    let state = app.state::<WgpuStage>();
    assert!(!wgpu_status(state.clone()).active);
    sync_wgpu_viewport(state.clone(), ViewportParams::default());
    clear_wgpu_frame(state);
}

#[test]
fn headless_offscreen_renderer_exercises_pipeline_when_adapter_exists() {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let Ok(adapter) =
        tauri::async_runtime::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            compatible_surface: None,
            force_fallback_adapter: true,
            apply_limit_buckets: false,
        }))
    else {
        return;
    };
    let Ok((device, queue)) =
        tauri::async_runtime::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("nvsf-test-device"),
            ..Default::default()
        }))
    else {
        return;
    };
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let (pipeline, sampler, bgl, uniform_buf) = build_renderer(&device, format);
    let (frame_tex, bg, fw, fh) = create_frame_texture(&device, &bgl, &sampler, &uniform_buf, 2, 2);
    let rgba = [255u8; 16];
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &frame_tex,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &rgba,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(8),
            rows_per_image: Some(2),
        },
        wgpu::Extent3d {
            width: fw,
            height: fh,
            depth_or_array_layers: 1,
        },
    );
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("nvsf-test-target"),
        size: wgpu::Extent3d {
            width: 64,
            height: 64,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let view = target.create_view(&wgpu::TextureViewDescriptor::default());
    let vp = ViewportParams {
        x: 4.0,
        y: 4.0,
        width: 56.0,
        height: 56.0,
        window_width: 64.0,
        window_height: 64.0,
        visible: true,
        ..ViewportParams::default()
    };
    let u = compute_uniforms(&vp, (fw, fh));
    queue.write_buffer(&uniform_buf, 0, u.as_bytes());
    let cmd = encode_stage_pass(&device, &view, &vp, (64, 64), &pipeline, Some(&bg));
    queue.submit(std::iter::once(cmd));
}
