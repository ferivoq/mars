#version 440

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec2 size;
    vec2 dots;
    vec2 latitudes;
    vec2 landLatitudes;
    vec2 sunAt;
    float dotRadius;
    vec4 dayColor;
    vec4 nightColor;
};

layout(binding = 1) uniform sampler2D land;

const float TWILIGHT_BEGINS = -0.12;
const float TWILIGHT_SPAN = 0.3;

void main()
{
    float latitude = mix(latitudes.x, latitudes.y, qt_TexCoord0.y);
    float landSpan = landLatitudes.x - landLatitudes.y;
    vec2 place = vec2(qt_TexCoord0.x, (landLatitudes.x - latitude) / landSpan) * dots;
    if (place.y < 0.0 || place.y >= dots.y) {
        fragColor = vec4(0.0);
        return;
    }
    vec2 centre = floor(place) + 0.5;
    vec2 dotSize = size / vec2(dots.x, dots.y * (latitudes.x - latitudes.y) / landSpan);
    float away = length((place - centre) * dotSize);
    float covered = clamp(dotRadius * dotSize.x - away + 0.5, 0.0, 1.0);
    covered *= step(0.5, texture(land, centre / dots).r);

    float longitudeAt = radians(centre.x / dots.x * 360.0 - 180.0);
    float latitudeAt = radians(landLatitudes.x - centre.y / dots.y * landSpan);
    float height = sin(latitudeAt) * sin(sunAt.y)
        + cos(latitudeAt) * cos(sunAt.y) * cos(longitudeAt - sunAt.x);
    float lit = clamp((height - TWILIGHT_BEGINS) / TWILIGHT_SPAN, 0.0, 1.0);
    fragColor = mix(nightColor, dayColor, lit) * covered * qt_Opacity;
}
