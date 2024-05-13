struct Vertex {
    float4 position;
    float4 normal;
    float4 uv;
};

struct MatrixRows {
    float4 rows[4];
};

struct Material {
    uint textureIndex;
    uint padding0;
    uint padding1;
    uint padding2;
    float4 tint;
};

struct DrawItem {
    vk::BufferPointer<Vertex, 16> vertices;
    vk::BufferPointer<uint, 4> indices;
    uint materialIndex;
    uint transformIndex;
    uint2 padding;
};

struct PushConstants {
    vk::BufferPointer<DrawItem, 16> draws;
    vk::BufferPointer<Material, 16> materials;
    vk::BufferPointer<MatrixRows, 16> transforms;
    vk::BufferPointer<MatrixRows, 16> scene;
};

[[vk::push_constant]] PushConstants pushConstants;
[[vk::binding(0, 0)]] Texture2D<float4> textures[];
[[vk::binding(1, 0)]] SamplerState textureSampler;

struct VertexOutput {
    float4 position : SV_Position;
    float2 uv;
    float3 normal;
    nointerpolation uint materialIndex;
};

[shader("vertex")]
VertexOutput vertMain(uint vertexId : SV_VertexID, uint drawId : SV_DrawIndex) {
    DrawItem draw = pushConstants.draws.getPtr()[drawId];

    uint index = draw.indices.getPtr()[vertexId];

    Vertex vertex = draw.vertices.getPtr()[index];

    MatrixRows model = pushConstants.transforms.getPtr()[draw.transformIndex];

    MatrixRows camera = pushConstants.scene.Get();

    VertexOutput output;

    float4 world = float4(dot(model.rows[0], vertex.position),
                          dot(model.rows[1], vertex.position),
                          dot(model.rows[2], vertex.position),
                          dot(model.rows[3], vertex.position));

    output.position = float4(dot(camera.rows[0], world),
                             dot(camera.rows[1], world),
                             dot(camera.rows[2], world),
                             dot(camera.rows[3], world));

    output.normal = float3(dot(model.rows[0], vertex.normal),
                           dot(model.rows[1], vertex.normal),
                           dot(model.rows[2], vertex.normal));

    output.uv = vertex.uv.xy;

    output.materialIndex = draw.materialIndex;

    return output;
}

[shader("fragment")]
float4 fragMain(VertexOutput input) : SV_Target {
    Material material = pushConstants.materials.getPtr()[input.materialIndex];

    float4 albedo = textures[NonUniformResourceIndex(material.textureIndex)]
        .Sample(textureSampler, input.uv) * material.tint;

    float lighting = 0.35 + 0.65 * saturate(
        dot(normalize(input.normal), normalize(float3(0.4, 0.8, 0.5)))
    );

    return float4(albedo.rgb * lighting, albedo.a);
}
