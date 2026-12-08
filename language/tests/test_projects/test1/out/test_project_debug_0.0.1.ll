; ModuleID = 'test_project'
source_filename = "test_project"
target datalayout = "e-m:o-p270:32:32-p271:32:32-p272:64:64-i64:64-i128:128-n32:64-S128-Fn32"
target triple = "arm64-apple-darwin27.2.0"

define void @"test_project::test"(i32 %0) {
main:
  ret void
}

define i32 @main() {
main:
  %a = alloca i32, align 4
  store i32 30, ptr %a, align 4
  ret i32 2343
}

!llvm.dbg.cu = !{!0}
!llvm.debug.version = !{!2}

!0 = distinct !DICompileUnit(language: DW_LANG_C, file: !1, producer: "Fog (ver.: 0.1.0) with LLVM 23.1.6", isOptimized: false, runtimeVersion: 1, emissionKind: FullDebug, splitDebugInlining: false, debugInfoForProfiling: true)
!1 = !DIFile(filename: "test_project", directory: "<UNUSED>")
!2 = !{i32 1}
