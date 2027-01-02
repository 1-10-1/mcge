struct PushConstants {
    vk::BufferPointer<float2, 8> positions;
};

[[vk::push_constant]] PushConstants pushConstants;

struct VertexOutput {
    float4 position : SV_Position;
    float3 color : COLOR0;
};

[shader("vertex")]
VertexOutput vertMain(uint vertexId : SV_VertexID) {
    float3 colors[3] = {
        float3(1.0, 0.0, 0.0),
        float3(0.0, 1.0, 0.0),
        float3(0.0, 0.0, 1.0),
    };
    VertexOutput output;

    output.position = float4(pushConstants.positions.getPtr()[vertexId], 0.0, 1.0);

    output.color = colors[vertexId];

    return output;
}

[shader("fragment")]
float4 fragMain(VertexOutput input) : SV_Target {
    return float4(input.color, 1.0);
}
