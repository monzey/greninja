struct Uniforms {
 size: vec2f, time: f32, pulse: f32,
 base: vec4f, hot: vec4f, cool: vec4f
}
@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var strokes: texture_2d<f32>;
@group(0) @binding(2) var linearClamp: sampler;
@vertex fn vertex(@builtin(vertex_index) i:u32)-> @builtin(position) vec4f {
 let v = vec2f(f32((i<<1u)&2u),f32(i&2u));
 return vec4f(v*2.-1.,0.,1.);
}
@fragment fn fragment(@builtin(position) pos:vec4f)-> @location(0) vec4f {
 let p = pos.xy/u.size.y;
 // Same projection as background-position: center; background-size: cover.
 let original = vec2f(textureDimensions(strokes));
 let scale = max(u.size.x / original.x, u.size.y / original.y);
 let pixel = (pos.xy - u.size*.5) / scale + original*.5;
 let stroke = textureSampleLevel(strokes, linearClamp, pixel / original, 0.);
 // The mask fixes the footprint. Only light travels down the illustrated line.
 let axis = pixel.x + .331*pixel.y;
 let distance = pixel.y - 340.*u.time + 56.*sin(axis*.065) + 32.*sin(axis*.029);
 let wave = fract(distance/179.);
 let glint = pow(1.-abs(2.*wave-1.),3.);
 let rainAlpha = stroke.a * (.015 + .72*glint);
 let light = min(vec3f(1.),stroke.rgb*1.14+vec3f(.28,.64,.65));

 let slash = abs(p.x + p.y*.48 - (1.-u.pulse)*2.65);
 let scan = exp(-29.*slash);
 let flash = clamp(scan*u.pulse*.82,0.,1.);
 let opacity = flash + rainAlpha*(1.-flash);
 return vec4f(u.hot.rgb*flash + light*rainAlpha*(1.-flash), opacity);
}