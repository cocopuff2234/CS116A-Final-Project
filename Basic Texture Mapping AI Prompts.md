Erik Thompson  
Professor Smith  
CS 116A  
15 November 2026

# Basic Texture Mapping AI Prompts

1. How does my spherical_uv() function convert a point on the canonical sphere into normalized texture coordinates? Explain how atan2(z, x) and acos(y) represent longitude and latitude.
2. Review the orientation of my Earth texture. Check the direction of u, the image's top-first row order, and the handling of the poles so that north is up and the continents are not mirrored.
3. How does Texture::sample() use bilinear interpolation to look up a color? Check horizontal wrapping at the longitude seam and vertical clamping at the north and south poles.
4. Review the texture lookup inside Sphere::hit(). Why should it use the local-space hit point instead of the world-space point when the sphere is translated, rotated, or scaled?
5. How does the sampled texture color become the diffuse color in shade_pixel() while preserving the material's specular color and Blinn–Phong shininess?
6. Review my Earth scene setup in earth_scene.rs. Check the camera framing, point-light placement, emissive star spheres, and whether the Earth correctly hides stars behind it.
