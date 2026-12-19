
vec3 _blend(vec3 base,vec3 blend)
{
   vec3 colNew=blend;
   #ifdef BM_MULTIPLY
       colNew=base*blend;
   #endif
   #ifdef BM_MULTIPLY_INV
       colNew=base* vec3(1.0)-blend;
   #endif
   #ifdef BM_AVERAGE
       colNew=((base + blend) / 2.0);
   #endif
   #ifdef BM_ADD
       colNew=min(base + blend, vec3(1.0));
   #endif
   #ifdef BM_SUBTRACT_ONE
       colNew=max(base + blend - vec3(1.0), vec3(0.0));
   #endif
   #ifdef BM_SUBTRACT
       colNew=base - blend;
   #endif
   #ifdef BM_DIFFERENCE
       colNew=abs(base - blend);
   #endif
   #ifdef BM_NEGATION
       colNew=(vec3(1.0) - abs(vec3(1.0) - base - blend));
   #endif
   #ifdef BM_EXCLUSION
       colNew=(base + blend - 2.0 * base * blend);
   #endif
   #ifdef BM_LIGHTEN
       colNew=max(blend, base);
   #endif
   #ifdef BM_DARKEN
       colNew=min(blend, base);
   #endif
   #ifdef BM_OVERLAY
      #define BlendOverlayf(base, blend)  (base < 0.5 ? (2.0 * base * blend) : (1.0 - 2.0 * (1.0 - base) * (1.0 - blend)))
      colNew=vec3(BlendOverlayf(base.r, blend.r),BlendOverlayf(base.g, blend.g),BlendOverlayf(base.b, blend.b));
   #endif
   #ifdef BM_SCREEN
      #define BlendScreenf(base, blend)       (1.0 - ((1.0 - base) * (1.0 - blend)))
      colNew=vec3(BlendScreenf(base.r, blend.r),BlendScreenf(base.g, blend.g),BlendScreenf(base.b, blend.b));
   #endif
   #ifdef BM_SOFTLIGHT
      #define BlendSoftLightf(base, blend)    ((blend < 0.5) ? (2.0 * base * blend + base * base * (1.0 - 2.0 * blend)) : (sqrt(base) * (2.0 * blend - 1.0) + 2.0 * base * (1.0 - blend)))
      colNew=vec3(BlendSoftLightf(base.r, blend.r),BlendSoftLightf(base.g, blend.g),BlendSoftLightf(base.b, blend.b));
   #endif
   #ifdef BM_HARDLIGHT
      #define BlendOverlayf(base, blend)  (base < 0.5 ? (2.0 * base * blend) : (1.0 - 2.0 * (1.0 - base) * (1.0 - blend)))
      colNew=vec3(BlendOverlayf(base.r, blend.r),BlendOverlayf(base.g, blend.g),BlendOverlayf(base.b, blend.b));
   #endif
   #ifdef BM_COLORDODGE
      #define BlendColorDodgef(base, blend)   ((blend == 1.0) ? blend : min(base / (1.0 - blend), 1.0))
      colNew=vec3(BlendColorDodgef(base.r, blend.r),BlendColorDodgef(base.g, blend.g),BlendColorDodgef(base.b, blend.b));
   #endif
   #ifdef BM_COLORBURN
      #define BlendColorBurnf(base, blend)    ((blend == 0.0) ? blend : max((1.0 - ((1.0 - base) / blend)), 0.0))
      colNew=vec3(BlendColorBurnf(base.r, blend.r),BlendColorBurnf(base.g, blend.g),BlendColorBurnf(base.b, blend.b));
   #endif
   return colNew;
}
vec4 cgl_blendPixel(vec4 base,vec4 col,float amount)
{
#ifdef BM_MATH_ADD
   return vec4(base.rgb+col.rgb*amount,1.0);
#endif
#ifdef BM_MATH_SUB
   return vec4(base.rgb-col.rgb*amount,1.0);
#endif
#ifdef BM_MATH_MUL
   return vec4(base.rgb*col.rgb*amount,1.0);
#endif
#ifdef BM_MATH_DIV
   return vec4(base.rgb/col.rgb*amount,1.0);
#endif
#ifndef BM_MATH
vec3 colNew=_blend(base.rgb,col.rgb);
float newA=clamp(base.a+(col.a*amount),0.,1.);
#ifdef BM_ALPHAMASKED
newA=base.a;
#endif
return vec4(
mix(colNew,base.rgb,1.0-(amount*col.a)),
newA);
#endif
}
