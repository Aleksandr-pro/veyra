# Meridian — Urban Green · 0.8.2
The previous street and vehicle physics are unchanged; this is a separate Android preview based on 0.8.1.

- Street and park trees now have smoothly tapered, leaning trunks, flared roots, six irregular branching crowns and layered leaf sprays on close meshes. Four alpha-tested sprays are derived from isolated blades in the CC0 source leaf UV texture; the color and shadow pass use the same atlas.
- Broadleaf crown spread, branch phase and tree height vary deterministically. Medium tiers use fewer branches and cards; far city tiers continue to prioritize the buildings. Existing streamed sectors, visibility, blockers and road coordinates are retained.
- Real grass and bark texture scans with normal and roughness data, color variation, rain response, tree beds, ornamental shrubs, steel grates, and sparse 3D grass blades near path edges. The entire park is not filled with expensive individual blades.
- Two RGB texture-array pairs and one RGBA alpha atlas. Existing array layer indices are unchanged. Texture unit 15 is shared with the existing winter panorama and restored after each city color pass. The four new material IDs do not alter winter or rural shaders.
- [Asset and license details](../assets/meridian/ATTRIBUTION.md). The game bundles the attribution separately.
- Capture modes: `meridian-park`, `meridian-park-road`, `meridian-park-rain`, `meridian-park-night`, `meridian-street-detail`. Physical handset FPS still needs validation.
