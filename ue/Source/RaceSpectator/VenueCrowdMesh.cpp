#include "VenueCrowdMesh.h"
#include "DynamicMeshBuilder.h"
#include "Engine/Engine.h"
#include "Materials/MaterialRenderProxy.h"
#include "Materials/Material.h"
#include "PrimitiveSceneProxy.h"
#include "PrimitiveUniformShaderParametersBuilder.h"
#include "SceneManagement.h"
#include "StaticMeshResources.h"
#if RHI_RAYTRACING
#include "RayTracingGeometry.h"
#include "RayTracingGeometryManagerInterface.h"
#include "RayTracingInstance.h"
#endif

#if WITH_EDITOR && WITH_DEV_AUTOMATION_TESTS && RHI_RAYTRACING
#include "GlobalShader.h"
#include "RayTracingGeometryInstance.h"
#include "RayTracingInstanceBufferUtil.h"
#include "RenderUtils.h"
#include "RenderGraphUtils.h"
#include "RHIGPUReadback.h"
#include "RHIUtilities.h"
#include "ShaderCompilerCore.h"

class FVenueCrowdRayQueryCS : public FGlobalShader
{
    DECLARE_GLOBAL_SHADER(FVenueCrowdRayQueryCS);
    SHADER_USE_PARAMETER_STRUCT(FVenueCrowdRayQueryCS, FGlobalShader);

    BEGIN_SHADER_PARAMETER_STRUCT(FParameters, )
        SHADER_PARAMETER_SRV(RaytracingAccelerationStructure, CrowdScene)
        SHADER_PARAMETER_UAV(RWStructuredBuffer<float2>, Hits)
        SHADER_PARAMETER(FVector4f, RayOffsets)
    END_SHADER_PARAMETER_STRUCT()

    static bool ShouldCompilePermutation(const FGlobalShaderPermutationParameters& Parameters)
    {
        return IsRayTracingEnabledForProject(Parameters.Platform) && RHISupportsInlineRayTracing(Parameters.Platform);
    }

    static void ModifyCompilationEnvironment(const FGlobalShaderPermutationParameters&, FShaderCompilerEnvironment& Environment)
    {
        Environment.CompilerFlags.Add(CFLAG_InlineRayTracing);
    }
};

IMPLEMENT_GLOBAL_SHADER(FVenueCrowdRayQueryCS, "/RaceSpectator/VenueCrowdRayQuery.usf", "MainCS", SF_Compute);
#endif

namespace
{
struct FCrowdRenderSection
{
    explicit FCrowdRenderSection(ERHIFeatureLevel::Type FeatureLevel) : Factory(FeatureLevel, "FCrowdRenderSection") {}

    TArray<FDynamicMeshVertex> InitialVertices;
    FStaticMeshVertexBuffers Vertices;
    FDynamicMeshIndexBuffer32 Indices;
    FLocalVertexFactory Factory;
    UMaterialInterface* Material = nullptr;
#if RHI_RAYTRACING
    FRayTracingGeometry Geometry;
#endif
};

class FCrowdSceneProxy final : public FPrimitiveSceneProxy
{
public:
    FCrowdSceneProxy(UVenueCrowdMesh* Component, const TArray<TArray<int32>>& IndicesBySection,
        const FVenueCrowdPose& Pose)
        : FPrimitiveSceneProxy(Component)
        , Relevance(Component->GetMaterialRelevance(GetScene().GetShaderPlatform()))
    {
        Sections.SetNum(IndicesBySection.Num());
        for (const FVenueCrowdSectionPose& Input : Pose)
        {
            if (IndicesBySection[Input.Index].IsEmpty()) continue;
            auto Section = MakeUnique<FCrowdRenderSection>(GetScene().GetFeatureLevel());
            Section->Material = Component->GetMaterial(Input.Index);
            if (!Section->Material) Section->Material = UMaterial::GetDefaultMaterial(MD_Surface);
            Section->Indices.Indices.Append(IndicesBySection[Input.Index]);
            auto& Vertices = Section->InitialVertices;
            Vertices.SetNumUninitialized(Input.Positions.Num());
            for (int32 I = 0; I < Vertices.Num(); ++I)
            {
                FDynamicMeshVertex& Vertex = Vertices[I];
                Vertex = FDynamicMeshVertex(FVector3f(Input.Positions[I]));
                Vertex.TangentX = FVector3f(1, 0, 0);
                Vertex.TangentZ = FVector3f(Input.Normals[I]);
                Vertex.TangentZ.Vector.W = 127;
                for (int32 UV = 0; UV < 4; ++UV) Vertex.TextureCoordinate[UV] = FVector2f::ZeroVector;
                Vertex.Color = FColor::White;
            }
            Sections[Input.Index] = MoveTemp(Section);
        }
    }

    void CreateRenderThreadResources(FRHICommandListBase& Cmd) override
    {
        for (const auto& Section : Sections)
        {
            if (!Section) continue;
            Section->Vertices.InitFromDynamicVertex(Cmd, &Section->Factory, Section->InitialVertices, 4);
            Section->InitialVertices.Empty();
            Section->Indices.InitResource(Cmd);
#if RHI_RAYTRACING
            if (IsRayTracingAllowed())
            {
                FRayTracingGeometryInitializer Initializer;
                Initializer.DebugName = TEXT("VenueCrowd");
                Initializer.IndexBuffer = Section->Indices.IndexBufferRHI;
                Initializer.TotalPrimitiveCount = Section->Indices.Indices.Num() / 3;
                Initializer.GeometryType = RTGT_Triangles;
                Initializer.bFastBuild = true;
                Initializer.bAllowUpdate = true;
                FRayTracingGeometrySegment& Segment = Initializer.Segments.AddDefaulted_GetRef();
                Segment.VertexBuffer = Section->Vertices.PositionVertexBuffer.VertexBufferRHI;
                Segment.MaxVertices = Section->Vertices.PositionVertexBuffer.GetNumVertices();
                Segment.NumPrimitives = Initializer.TotalPrimitiveCount;
                Section->Geometry.SetInitializer(Initializer);
                Section->Geometry.InitResource(Cmd);
                BuildGeometry(Cmd.GetAsImmediate(), Section->Geometry);
            }
#endif
        }
    }

    ~FCrowdSceneProxy() override
    {
        for (const auto& Section : Sections)
        {
            if (!Section) continue;
#if RHI_RAYTRACING
            if (Section->Geometry.IsInitialized()) Section->Geometry.ReleaseResource();
#endif
            Section->Factory.ReleaseResource();
            Section->Indices.ReleaseResource();
            Section->Vertices.ColorVertexBuffer.ReleaseResource();
            Section->Vertices.StaticMeshVertexBuffer.ReleaseResource();
            Section->Vertices.PositionVertexBuffer.ReleaseResource();
        }
    }

    void UpdatePose(FRHICommandListImmediate& Cmd, const FVenueCrowdPose& Pose)
    {
#if RHI_RAYTRACING
        TArray<FRayTracingGeometryBuildParams, TInlineAllocator<8>> Refits;
#endif
        for (const auto& Input : Pose)
        {
            const auto& Section = Sections[Input.Index];
            if (!Section) continue;
            auto& Positions = Section->Vertices.PositionVertexBuffer;
            auto& Tangents = Section->Vertices.StaticMeshVertexBuffer;
            for (int32 I = 0; I < Input.Positions.Num(); ++I)
            {
                Positions.VertexPosition(I) = FVector3f(Input.Positions[I]);
                // Reconstruct the same tangent frame as PMC's dynamic vertex conversion.
                FDynamicMeshVertex Vertex;
                Vertex.TangentX = FVector3f(1, 0, 0);
                Vertex.TangentZ = FVector3f(Input.Normals[I]);
                Vertex.TangentZ.Vector.W = 127;
                Tangents.SetVertexTangents(I, Vertex.TangentX.ToFVector3f(), Vertex.GetTangentY(), Vertex.TangentZ.ToFVector3f());
            }
            Upload(Cmd, Positions.VertexBufferRHI, Positions.GetVertexData(), Positions.GetNumVertices() * Positions.GetStride());
            Upload(Cmd, Tangents.TangentsVertexBuffer.VertexBufferRHI, Tangents.GetTangentData(), Tangents.GetTangentSize());
#if RHI_RAYTRACING
            auto& Geometry = Section->Geometry;
            if (Geometry.IsInitialized())
            {
                if (!Geometry.GetRHI() && IsRayTracingEnabled()) Geometry.UpdateRHI(Cmd);
                if (Geometry.HasPendingBuildRequest())
                {
                    BuildGeometry(Cmd, Geometry);
                }
                else if (Geometry.GetRHI())
                {
                    // The topology and the position buffer binding stay fixed.
                    // Record the refit after the upload, before the scene gathers instances.
                    auto& Refit = Refits.AddDefaulted_GetRef();
                    Refit.Geometry = Geometry.GetRHI();
                    Refit.BuildMode = EAccelerationStructureBuildMode::Update;
                }
            }
#endif
        }
#if RHI_RAYTRACING
        if (!Refits.IsEmpty()) Cmd.BuildAccelerationStructures(Refits);
#endif
    }

    void GetDynamicMeshElements(const TArray<const FSceneView*>& Views, const FSceneViewFamily& ViewFamily,
        uint32 Visibility, FMeshElementCollector& Collector) const override
    {
        FColoredMaterialRenderProxy* Wireframe = nullptr;
        if (AllowDebugViewmodes() && ViewFamily.EngineShowFlags.Wireframe && GEngine && GEngine->WireframeMaterial)
        {
            Wireframe = new FColoredMaterialRenderProxy(GEngine->WireframeMaterial->GetRenderProxy(),
                FLinearColor(0, 0.5f, 1.f));
            Collector.RegisterOneFrameMaterialProxy(Wireframe);
        }
        for (int32 View = 0; View < Views.Num(); ++View)
        {
            if (!(Visibility & (1u << View))) continue;
            for (const auto& Section : Sections)
            {
                if (!Section) continue;
                FMeshBatch& Mesh = Collector.AllocateMesh();
                FillMesh(*Section, Mesh, Collector);
                if (Wireframe)
                {
                    Mesh.MaterialRenderProxy = Wireframe;
                    Mesh.bWireframe = true;
                }
                Collector.AddMesh(View, Mesh);
            }
#if !(UE_BUILD_SHIPPING || UE_BUILD_TEST)
            RenderBounds(Collector.GetPDI(View), ViewFamily.EngineShowFlags, GetBounds(), IsSelected());
#endif
        }
    }

    FPrimitiveViewRelevance GetViewRelevance(const FSceneView* View) const override
    {
        FPrimitiveViewRelevance Result;
        Result.bDrawRelevance = IsShown(View);
        Result.bShadowRelevance = IsShadowCast(View);
        Result.bDynamicRelevance = true;
        Result.bRenderInMainPass = ShouldRenderInMainPass();
        Result.bUsesLightingChannels = GetLightingChannelMask() != GetDefaultLightingChannelMask();
        Result.bRenderCustomDepth = ShouldRenderCustomDepth();
        Result.bTranslucentSelfShadow = bCastVolumetricTranslucentShadow;
        Relevance.SetPrimitiveViewRelevance(Result);
        Result.bVelocityRelevance = DrawsVelocity() && Result.bOpaque && Result.bRenderInMainPass;
        return Result;
    }

#if WITH_EDITOR && WITH_DEV_AUTOMATION_TESTS && RHI_RAYTRACING
    bool TraceTestRays(FRHICommandListImmediate& Cmd, FVector2f (&Hits)[4],
        FRayTracingGeometryRHIRef (&Geometries)[2]) const;
#endif

    bool CanBeOccluded() const override { return !Relevance.bDisableDepthTest; }
    uint32 GetMemoryFootprint() const override { return sizeof(*this) + Sections.GetAllocatedSize(); }
    SIZE_T GetTypeHash() const override
    {
        static int32 Type;
        return reinterpret_cast<SIZE_T>(&Type);
    }

#if RHI_RAYTRACING
    bool IsRayTracingRelevant() const override { return true; }
    bool HasRayTracingRepresentation() const override { return true; }

    void GetDynamicRayTracingInstances(FRayTracingInstanceCollector& Collector) override
    {
        static const auto* Enabled = IConsoleManager::Get().FindTConsoleVariableDataInt(TEXT("r.RayTracing.Geometry.ProceduralMeshes"));
        const uint32 Visibility = Collector.GetVisibilityMap();
        if (!Visibility || (Enabled && !Enabled->GetValueOnRenderThread())) return;
        const auto Views = Collector.GetViews();
        for (const auto& Section : Sections)
        {
            if (!Section || !Section->Geometry.IsValid() || Section->Geometry.IsEvicted()
                || Section->Geometry.HasPendingBuildRequest()) continue;
            FRayTracingInstance Instance;
            Instance.Geometry = &Section->Geometry;
            Instance.InstanceTransforms.Add(GetLocalToWorld());
            FMeshBatch& Mesh = Instance.Materials.AddDefaulted_GetRef();
            FillMesh(*Section, Mesh, Collector);
            Mesh.SegmentIndex = 0;
            Mesh.CastRayTracedShadow = IsShadowCast(Views[FMath::CountTrailingZeros(Visibility)]);
            for (int32 View = 0; View < Views.Num(); ++View)
            {
                if (Visibility & (1u << View)) Collector.AddRayTracingInstance(View, Instance);
            }
        }
    }
#endif

private:
#if RHI_RAYTRACING
    static void BuildGeometry(FRHIComputeCommandList& Cmd, const FRayTracingGeometry& Geometry)
    {
        // The dynamic instance collector requires a built BLAS even when the
        // scene's regular geometry build budget has already been exhausted.
        if (!Geometry.HasPendingBuildRequest()) return;
        const FRayTracingGeometry* Pending = &Geometry;
        GRayTracingGeometryManager->ForceBuildIfPending(Cmd, MakeArrayView(&Pending, 1));
    }
#endif

    static void Upload(FRHICommandListBase& Cmd, FRHIBuffer* Buffer, const void* Source, uint32 Size)
    {
        void* Destination = Cmd.LockBuffer(Buffer, 0, Size, RLM_WriteOnly);
        FMemory::Memcpy(Destination, Source, Size);
        Cmd.UnlockBuffer(Buffer);
    }

    template<typename CollectorType>
    void FillMesh(const FCrowdRenderSection& Section, FMeshBatch& Mesh, CollectorType& Collector) const
    {
        Mesh.VertexFactory = &Section.Factory;
        Mesh.MaterialRenderProxy = Section.Material->GetRenderProxy();
        Mesh.ReverseCulling = IsLocalToWorldDeterminantNegative();
        Mesh.Type = PT_TriangleList;
        Mesh.DepthPriorityGroup = SDPG_World;
        Mesh.bCanApplyViewModeOverrides = false;

        auto& Uniform = Collector.template AllocateOneFrameResource<FDynamicPrimitiveUniformBuffer>();
        FPrimitiveUniformShaderParametersBuilder Builder;
        BuildUniformShaderParameters(Builder);
        Uniform.Set(Collector.GetRHICommandList(), Builder);

        FMeshBatchElement& Element = Mesh.Elements[0];
        Element.PrimitiveUniformBufferResource = &Uniform.UniformBuffer;
        Element.IndexBuffer = &Section.Indices;
        Element.FirstIndex = 0;
        Element.NumPrimitives = Section.Indices.Indices.Num() / 3;
        Element.MinVertexIndex = 0;
        Element.MaxVertexIndex = Section.Vertices.PositionVertexBuffer.GetNumVertices() - 1;
    }

    TArray<TUniquePtr<FCrowdRenderSection>> Sections;
    FMaterialRelevance Relevance;
};
}

#if WITH_EDITOR && WITH_DEV_AUTOMATION_TESTS && RHI_RAYTRACING
bool FCrowdSceneProxy::TraceTestRays(FRHICommandListImmediate& Cmd, FVector2f (&Hits)[4],
    FRayTracingGeometryRHIRef (&Geometries)[2]) const
{
    FRayTracingGeometryInstance Instances[2];
    const FMatrix Transform = GetLocalToWorld();
    for (int32 Index = 0; Index < UE_ARRAY_COUNT(Instances); ++Index)
    {
        if (!Sections.IsValidIndex(Index) || !Sections[Index]) return false;
        const auto& Geometry = Sections[Index]->Geometry;
        if (!Geometry.IsValid() || Geometry.IsEvicted() || Geometry.HasPendingBuildRequest()) return false;
        Geometries[Index] = Geometry.GetRHI();
        auto& Instance = Instances[Index];
        Instance.GeometryRHI = Geometries[Index];
        Instance.NumTransforms = 1;
        Instance.Transforms = MakeArrayView(&Transform, 1);
        Instance.DefaultUserData = Index + 1;
        Instance.InstanceContributionToHitGroupIndex = 0;
    }

    FRayTracingInstanceBufferBuilder Builder;
    Builder.Init(Instances, FVector::ZeroVector);
    FRayTracingSceneInitializer Initializer;
    Initializer.DebugName = TEXT("VenueCrowdTestTLAS");
    Initializer.MaxNumInstances = Builder.GetMaxNumInstances();
    Initializer.BuildFlags = ERayTracingAccelerationStructureFlags::FastTrace;
    auto TestScene = RHICreateRayTracingScene(MoveTemp(Initializer));
    const auto Size = RHICalcRayTracingSceneSize(TestScene->GetInitializer());
    auto SceneBuffer = Cmd.CreateBuffer(FRHIBufferCreateDesc::Create(TEXT("VenueCrowdTestTLAS"), uint32(Size.ResultSize),
        0, BUF_AccelerationStructure).SetInitialState(ERHIAccess::BVHWrite));
    auto Scratch = Cmd.CreateBuffer(FRHIBufferCreateDesc::Create(TEXT("VenueCrowdTestScratch"), uint32(Size.BuildScratchSize),
        GRHIRayTracingScratchBufferAlignment, BUF_UnorderedAccess).SetInitialState(ERHIAccess::UAVCompute));

    FRWBufferStructured InstanceBuffer;
    InstanceBuffer.Initialize(Cmd, TEXT("VenueCrowdTestInstances"), GRHIRayTracingInstanceDescriptorSize, Builder.GetMaxNumInstances());
    FRWBufferStructured Contributions;
    if (GRHIGlobals.RayTracing.RequiresSeparateHitGroupContributionsBuffer)
    {
        Contributions.Initialize(Cmd, TEXT("VenueCrowdTestContributions"), sizeof(uint32), Builder.GetMaxNumInstances());
    }
    Builder.FillRayTracingInstanceUploadBuffer(Cmd);
    Builder.FillAccelerationStructureAddressesBuffer(Cmd);
    Builder.BuildRayTracingInstanceBuffer(Cmd, nullptr, nullptr, nullptr, InstanceBuffer.UAV, Contributions.UAV,
        Builder.GetMaxNumInstances(), nullptr, false, nullptr, 0, nullptr);
    Cmd.BindAccelerationStructureMemory(TestScene, SceneBuffer, 0);

    FRayTracingSceneBuildParams Build;
    Build.Scene = TestScene;
    Build.ScratchBuffer = Scratch;
    Build.InstanceBuffer = InstanceBuffer.Buffer;
    Build.HitGroupContributionsBuffer = Contributions.Buffer;
    Build.ReferencedGeometries = Builder.GetReferencedGeometries();
    Build.NumInstances = Builder.GetMaxNumInstances();
    Cmd.Transition(FRHITransitionInfo(InstanceBuffer.Buffer, ERHIAccess::UAVMask, ERHIAccess::SRVCompute));
    Cmd.BuildAccelerationStructure(Build);
    Cmd.Transition(FRHITransitionInfo(TestScene.GetReference(), ERHIAccess::BVHWrite, ERHIAccess::BVHRead));

    auto SceneView = Cmd.CreateShaderResourceView(FShaderResourceViewInitializer(SceneBuffer, TestScene, 0));
    auto Result = Cmd.CreateBuffer(FRHIBufferCreateDesc::CreateStructured<FVector2f>(TEXT("VenueCrowdTestHits"), 4)
        .AddUsage(BUF_UnorderedAccess).SetInitialState(ERHIAccess::UAVCompute));
    auto ResultView = Cmd.CreateUnorderedAccessView(Result, FRHIViewDesc::CreateBufferUAV()
        .SetType(FRHIViewDesc::EBufferType::Structured).SetStride(sizeof(FVector2f)).SetNumElements(4));
    FVenueCrowdRayQueryCS::FParameters Parameters;
    Parameters.CrowdScene = SceneView;
    Parameters.Hits = ResultView;
    Parameters.RayOffsets = FVector4f(-90, -30, 30, 90);
    TShaderMapRef<FVenueCrowdRayQueryCS> Shader(GetGlobalShaderMap(GetScene().GetShaderPlatform()));
    FComputeShaderUtils::Dispatch(Cmd, Shader, Parameters, FIntVector(1, 1, 1));

    FRHIGPUBufferReadback Readback(TEXT("VenueCrowdTestHits"));
    Cmd.Transition(FRHITransitionInfo(Result, ERHIAccess::UAVCompute, ERHIAccess::CopySrc));
    Readback.EnqueueCopy(Cmd, Result, sizeof(Hits));
    Cmd.SubmitAndBlockUntilGPUIdle();
    if (!Readback.IsReady()) return false;
    const void* Data = Readback.Lock(sizeof(Hits));
    if (!Data) return false;
    FMemory::Memcpy(Hits, Data, sizeof(Hits));
    Readback.Unlock();
    return true;
}
#endif

void UVenueCrowdMesh::AddSection(int32 Index, const TArray<int32>& Indices,
    const TArray<FVector>& Positions, const TArray<FVector>& Normals)
{
    check(!IsRegistered() && Index >= IndicesBySection.Num() && Positions.Num() == Normals.Num());
    IndicesBySection.SetNum(Index + 1);
    IndicesBySection[Index] = Indices;
    RestPose.Add({Index, Positions, Normals});
}

void UVenueCrowdMesh::SetPose(TSharedRef<const FVenueCrowdPose, ESPMode::ThreadSafe> Pose)
{
    LatestPose = MoveTemp(Pose);
    MarkRenderDynamicDataDirty();
}

FPrimitiveSceneProxy* UVenueCrowdMesh::CreateSceneProxy()
{
    return RestPose.IsEmpty() ? nullptr : new FCrowdSceneProxy(this, IndicesBySection,
        LatestPose->IsEmpty() ? RestPose : *LatestPose);
}

FBoxSphereBounds UVenueCrowdMesh::CalcBounds(const FTransform& LocalToWorld) const
{
    return FBoxSphereBounds(MotionBounds.IsValid ? MotionBounds : FBox(FVector::ZeroVector, FVector::ZeroVector))
        .TransformBy(LocalToWorld);
}

void UVenueCrowdMesh::SendRenderDynamicData_Concurrent()
{
    Super::SendRenderDynamicData_Concurrent();
    auto* Proxy = static_cast<FCrowdSceneProxy*>(SceneProxy);
    if (!Proxy || LatestPose->IsEmpty()) return;
    ENQUEUE_RENDER_COMMAND(UpdateVenueCrowdPose)(
        [Proxy, Pose = LatestPose](FRHICommandListImmediate& Cmd) { Proxy->UpdatePose(Cmd, *Pose); });
}

#if WITH_DEV_AUTOMATION_TESTS
#include "Components/SceneCaptureComponent2D.h"
#include "Engine/TextureRenderTarget2D.h"
#include "Engine/World.h"
#include "Misc/AutomationTest.h"

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FVenueCrowdRenderLifecycleTest, "RaceSpectator.Crowd.RenderLifecycle",
    EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)

bool FVenueCrowdRenderLifecycleTest::RunTest(const FString&)
{
    if (GUsingNullRHI)
    {
        AddInfo(TEXT("RenderLifecycle requires a graphics RHI"));
        return true;
    }

    UWorld* World = UWorld::CreateWorld(EWorldType::Game, false);
    AActor* Actor = World->SpawnActor<AActor>();
    auto* Crowd = NewObject<UVenueCrowdMesh>(Actor);
    const TArray<FVector> Positions = {FVector(100,-40,-40), FVector(100,40,-40), FVector(100,0,40)};
    const TArray<FVector> Normals = {-FVector::ForwardVector, -FVector::ForwardVector, -FVector::ForwardVector};
    Crowd->AddSection(2, {0,2,1, 0,1,2}, Positions, Normals);
    Crowd->SetMotionBounds(FBox(FVector(100,-40,-40), FVector(240,40,40)));
    Crowd->RegisterComponent();

    auto* Capture = NewObject<USceneCaptureComponent2D>(Actor);
    Capture->bCaptureEveryFrame = false;
    Capture->bCaptureOnMovement = false;
    Capture->bUseRayTracingIfEnabled = true;
    Capture->CaptureSource = SCS_SceneDepth;
    auto* Target = NewObject<UTextureRenderTarget2D>(Capture);
    Target->InitCustomFormat(32, 32, PF_A32B32G32R32F, true);
    Capture->TextureTarget = Target;
    Capture->RegisterComponent();

    auto CheckDepth = [this, Capture, Target](const TCHAR* Label, float Expected)
    {
        Capture->CaptureScene();
        TArray<FLinearColor> Pixels;
        FReadSurfaceDataFlags Flags(RCM_MinMax);
        if (TestTrue(TEXT("Read scene depth"), Target->GameThread_GetRenderTargetResource()->ReadLinearColorPixels(Pixels, Flags))
            && TestEqual(TEXT("Depth buffer pixel count"), Pixels.Num(), 32 * 32))
        {
            TestTrue(FString::Printf(TEXT("%s (%f instead of %f)"), Label, Pixels[16 * 32 + 16].R, Expected),
                FMath::IsNearlyEqual(Pixels[16 * 32 + 16].R, Expected, 1.f));
        }
    };
    auto SetDepth = [Crowd, &Positions, &Normals](double Depth)
    {
        auto Pose = MakeShared<FVenueCrowdPose, ESPMode::ThreadSafe>();
        auto& Section = Pose->Add_GetRef({2, Positions, Normals});
        for (FVector& Position : Section.Positions) Position.X = Depth;
        Crowd->SetPose(MoveTemp(Pose));
    };

    CheckDepth(TEXT("Initial raster depth"), 100.f);
    SetDepth(150);
    SetDepth(180);
    CheckDepth(TEXT("Latest raster depth after rapid updates"), 180.f);
    SetDepth(220);
    Crowd->UnregisterComponent();
    Crowd->RegisterComponent();
    CheckDepth(TEXT("Recreated proxy starts at the latest depth"), 220.f);
    SetDepth(240);
    World->SendAllEndOfFrameUpdates();
    World->DestroyWorld(false);
    FlushRenderingCommands();
    return true;
}
#endif

#if WITH_EDITOR && WITH_DEV_AUTOMATION_TESTS && RHI_RAYTRACING
#include "CanvasTypes.h"
#include "EngineModule.h"
#include "LegacyScreenPercentageDriver.h"
#include "RendererInterface.h"
#include "SceneView.h"
#include "Materials/MaterialExpressionConstant3Vector.h"
#include "ShaderCompiler.h"

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FVenueCrowdHWRTTest, "RaceSpectator.Crowd.HWRTGeometry",
    EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)

bool FVenueCrowdHWRTTest::RunTest(const FString&)
{
    if (!IsRayTracingEnabled() || !GRHISupportsInlineRayTracing)
    {
        AddError(TEXT("HWRTGeometry requires active hardware inline ray tracing"));
        return false;
    }

    UWorld* World = UWorld::CreateWorld(EWorldType::Game, false);
    AActor* Actor = World->SpawnActor<AActor>();
    auto* Crowd = NewObject<UVenueCrowdMesh>(Actor);
    const TArray<FVector> Normals = {-FVector::ForwardVector, -FVector::ForwardVector, -FVector::ForwardVector};
    auto MakePose = [&Normals](bool bMoved)
    {
        auto Pose = MakeShared<FVenueCrowdPose, ESPMode::ThreadSafe>();
        for (int32 Index = 0; Index < 2; ++Index)
        {
            const double X = 100 + Index * 20 + (bMoved ? 60 : 0);
            const double Y = -90 + Index * 120 + (bMoved ? 60 : 0);
            Pose->Add({Index, {{X, Y-20, -20}, {X, Y+20, -20}, {X, Y, 20}}, Normals});
        }
        return Pose;
    };
    const auto InitialPose = MakePose(false);
    for (const auto& Section : *InitialPose)
    {
        Crowd->AddSection(Section.Index, {0, 2, 1}, Section.Positions, Section.Normals);
    }
    Crowd->SetMotionBounds(FBox(FVector(100, -110, -20), FVector(180, 110, 20)));
    Crowd->RegisterComponent();

    FRayTracingGeometryRHIRef InitialBLAS[2];
    FRayTracingGeometryRHIRef RecreatedBLAS[2];
    auto CheckPose = [&](const TCHAR* Phase, bool bMoved, FRayTracingGeometryRHIRef (&BLAS)[2], bool bRemember)
    {
        World->SendAllEndOfFrameUpdates();
        auto* Proxy = static_cast<const FCrowdSceneProxy*>(Crowd->GetSceneProxy());
        FVector2f Hits[4];
        FRayTracingGeometryRHIRef Observed[2];
        bool bRead = false;
        ENQUEUE_RENDER_COMMAND(TraceVenueCrowdTestRays)(
            [Proxy, &Hits, &Observed, &bRead](FRHICommandListImmediate& Cmd)
            {
                bRead = Proxy && Proxy->TraceTestRays(Cmd, Hits, Observed);
            });
        FlushRenderingCommands();
        if (!TestTrue(FString::Printf(TEXT("%s readback"), Phase), bRead)) return;
        for (int32 Index = 0; Index < 2; ++Index)
        {
            if (bRemember) BLAS[Index] = Observed[Index];
            else TestTrue(FString::Printf(TEXT("%s section %d keeps its BLAS"), Phase, Index), BLAS[Index] == Observed[Index]);
            const auto Hit = Hits[Index * 2 + int32(bMoved)];
            const auto Miss = Hits[Index * 2 + int32(!bMoved)];
            const float Expected = 100.f + Index * 20.f + (bMoved ? 60.f : 0.f);
            AddInfo(FString::Printf(TEXT("%s section %d: hit distance %.2f id %.0f, inactive distance %.2f id %.0f"),
                Phase, Index, Hit.X, Hit.Y, Miss.X, Miss.Y));
            TestTrue(FString::Printf(TEXT("%s section %d expected distance and ID"), Phase, Index),
                FMath::IsNearlyEqual(Hit.X, Expected, 0.1f) && Hit.Y == Index + 1);
            TestTrue(FString::Printf(TEXT("%s section %d inactive position misses"), Phase, Index), Miss == FVector2f(-1, -1));
        }
    };
    CheckPose(TEXT("Initial"), false, InitialBLAS, true);
    Crowd->SetPose(MakePose(true));
    CheckPose(TEXT("Forward seek"), true, InitialBLAS, false);
    Crowd->UnregisterComponent();
    Crowd->RegisterComponent();
    CheckPose(TEXT("Reregistered"), true, RecreatedBLAS, true);
    for (int32 Index = 0; Index < 2; ++Index)
    {
        TestTrue(FString::Printf(TEXT("Section %d creates a new BLAS on registration"), Index),
            InitialBLAS[Index] && RecreatedBLAS[Index] && InitialBLAS[Index] != RecreatedBLAS[Index]);
    }
    Crowd->SetPose(InitialPose);
    CheckPose(TEXT("Reverse seek"), false, RecreatedBLAS, false);
    World->DestroyWorld(false);
    FlushRenderingCommands();
    return true;
}
#endif

// Disabled: the RT-debug BaseColor harness returns black even for a stock ProceduralMeshComponent
// (control run 2026-12-16), so it cannot judge RT material binding. Re-enable once the harness works.
#if WITH_EDITOR && WITH_DEV_AUTOMATION_TESTS && RHI_RAYTRACING
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FVenueCrowdHWRTMaterialTest, "RaceSpectator.Crowd.HWRTMaterial",
    EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter | EAutomationTestFlags::Disabled)

bool FVenueCrowdHWRTMaterialTest::RunTest(const FString&)
{
    auto* Mode = IConsoleManager::Get().FindConsoleVariable(TEXT("r.RayTracing.Visualize"));
    if (!IsRayTracingEnabled() || !GRHISupportsRayTracingShaders || !Mode)
    {
        AddError(TEXT("HWRTMaterial requires the hardware material pipeline and visualization command"));
        return false;
    }

    UWorld* World = UWorld::CreateWorld(EWorldType::Game, false);
    AActor* Actor = World->SpawnActor<AActor>();
    auto* Crowd = NewObject<UVenueCrowdMesh>(Actor);
    auto MakeMaterial = [](const FLinearColor& Color)
    {
        auto* Material = NewObject<UMaterial>(GetTransientPackage());
        auto* Expression = NewObject<UMaterialExpressionConstant3Vector>(Material);
        Expression->Constant = Color;
        Material->GetExpressionCollection().AddExpression(Expression);
        Material->GetEditorOnlyData()->BaseColor.Connect(0, Expression);
        Material->TwoSided = true;
        Material->ForceRecompileForRendering();
        return Material;
    };
    UMaterial* Red = MakeMaterial(FLinearColor::Red);
    UMaterial* Green = MakeMaterial(FLinearColor::Green);
    GShaderCompilingManager->FinishAllCompilation();

    const TArray<FVector> Normals = {-FVector::ForwardVector, -FVector::ForwardVector, -FVector::ForwardVector};
    for (int32 Index = 0; Index < 2; ++Index)
    {
        const double Y = Index == 0 ? -40 : 40;
        Crowd->AddSection(Index, {0, 2, 1}, {{100, Y-30, -40}, {100, Y+30, -40}, {100, Y, 40}}, Normals);
    }
    Crowd->SetMotionBounds(FBox(FVector(100, -70, -40), FVector(100, 70, 40)));
    Crowd->SetMaterial(0, Red);
    Crowd->SetMaterial(1, Green);
    Crowd->RegisterComponent();

    auto* Target = NewObject<UTextureRenderTarget2D>(Actor);
    Target->InitCustomFormat(64, 64, PF_A32B32G32R32F, true);
    Target->UpdateResourceImmediate(true);

    const FString OldMode = Mode->GetString();
    const auto OldPriority = EConsoleVariableFlags(Mode->GetFlags() & ECVF_SetByMask);
    Mode->Set(TEXT("BaseColor"), OldPriority);
    auto CheckMaterials = [&](const TCHAR* Phase, bool bRedOnLeft)
    {
        World->SendAllEndOfFrameUpdates();
        FTextureRenderTargetResource* Resource = Target->GameThread_GetRenderTargetResource();
        FEngineShowFlags ShowFlags(ESFIM_Game);
        ShowFlags.SetRayTracingDebug(true);
        ShowFlags.SetEyeAdaptation(false);
        FSceneViewFamilyContext Family(FSceneViewFamily::ConstructionValues(Resource, World->Scene, ShowFlags)
            .SetTime(FGameTime::GetTimeSinceAppStart()).SetRealtimeUpdate(true));
        Family.SetScreenPercentageInterface(new FLegacyScreenPercentageDriver(Family, 1.0f));
        FSceneViewInitOptions ViewOptions;
        ViewOptions.ViewFamily = &Family;
        ViewOptions.SetViewRectangle(FIntRect(0, 0, 64, 64));
        ViewOptions.ViewRotationMatrix = FMatrix(FPlane(0, 0, 1, 0), FPlane(1, 0, 0, 0),
            FPlane(0, 1, 0, 0), FPlane(0, 0, 0, 1));
        ViewOptions.ProjectionMatrix = FReversedZPerspectiveMatrix(PI / 4.0, 1.0, 1.0, 1.0);
        FSceneView* View = new FSceneView(ViewOptions);
        View->CurrentRayTracingDebugVisualizationMode = TEXT("BaseColor");
        Family.Views.Add(View);
        FCanvas Canvas(Resource, nullptr, World, World->Scene->GetFeatureLevel());
        GetRendererModule().BeginRenderingViewFamily(&Canvas, &Family);
        TArray<FLinearColor> Pixels;
        FReadSurfaceDataFlags Flags(RCM_MinMax);
        if (!TestTrue(TEXT("Read ray tracing debug output"),
                Target->GameThread_GetRenderTargetResource()->ReadLinearColorPixels(Pixels, Flags))
            || !TestEqual(TEXT("Ray tracing debug pixel count"), Pixels.Num(), 64 * 64)) return;
        const FLinearColor Left = Pixels[32 * 64 + 19];
        const FLinearColor Right = Pixels[32 * 64 + 45];
        AddInfo(FString::Printf(TEXT("%s: left %s, right %s"), Phase, *Left.ToString(), *Right.ToString()));
        const FLinearColor RedPixel = bRedOnLeft ? Left : Right;
        const FLinearColor GreenPixel = bRedOnLeft ? Right : Left;
        TestTrue(FString::Printf(TEXT("%s red section"), Phase), RedPixel.R > 0.5f && RedPixel.G < 0.15f && RedPixel.B < 0.15f);
        TestTrue(FString::Printf(TEXT("%s green section"), Phase), GreenPixel.G > 0.5f && GreenPixel.R < 0.15f && GreenPixel.B < 0.15f);
    };

    CheckMaterials(TEXT("Initial materials"), true);
    Crowd->SetMaterial(0, Green);
    Crowd->SetMaterial(1, Red);
    CheckMaterials(TEXT("Swapped materials"), false);
    Mode->Set(*OldMode, OldPriority);
    World->DestroyWorld(false);
    FlushRenderingCommands();
    return true;
}
#endif
