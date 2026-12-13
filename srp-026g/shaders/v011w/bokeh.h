// 0.11e quality 3. A farther sample cannot blur over the focused foreground.
half3 bokeh_color(half2 uv, half frame_depth)
{
	static const int radius 			= clamp(bokeh_dof_radius, 0.0h, 12.0h);	// 0.11e (0.10b: min(r, 24))
	half  current_radius 				= saturate(get_blurriness(frame_depth)) * radius + 0.5h;
	half3 avg_blurred_color 			= half3(0.0h, 0.0h, 0.0h);
	half  total_attenuation			= 0.0h;

	LOOP for(int y = -radius; y <= radius; y++)
	{
		LOOP for(int x = -radius; x <= radius; x++)
		{
			half image_template		= 1.0h;

#if CONFIG_USE_BOKEH_IMAGE
			half2 image_uv = 0.5h * half2(x, y) / radius + 0.5h;
#if TARGET_026G
			image_template = t_bokeh_image.SampleLevel(s_linear, image_uv, 0).r;
#else
			image_template = t_bokeh_image.Sample(s_linear, image_uv).r;
#endif
#endif // CONFIG_USE_BOKEH_IMAGE

			half2 sample_uv 			= uv + bokeh_dof_density * half2(x, y) * screen_res.zw;

			half3 sample_frame_color	= IN_HDR_COLOR(t_frame_color.SampleLevel(s_material1, sample_uv, 0).rgb);
			half  sample_depth			= gbuffer_read_frame_depth(sample_uv);
			half  sample_radius 		= saturate(get_blurriness(sample_depth)) * radius + 0.5h;

			sample_radius 				= lerp(
				sample_radius,
				current_radius,
				sample_depth > frame_depth && current_radius < sample_radius
				);

			half to_current_center 	= length( half2(x, y) );
			half attenuation 			= image_template * saturate( sample_radius - to_current_center ) / pow(sample_radius, 2);

			total_attenuation			+= attenuation;
			avg_blurred_color 			+= attenuation * sample_frame_color.rgb;
		}
	}

	return avg_blurred_color.rgb / total_attenuation;
}
