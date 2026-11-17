import AVFoundation
import CoreVideo
import Foundation
// Test-fixture utility only; the application itself is Rust. No user media is read.
let url=URL(fileURLWithPath:CommandLine.arguments.dropFirst().first ?? "/tmp/dreamlist-video-fixture.mp4")
try? FileManager.default.removeItem(at:url)
let writer=try AVAssetWriter(outputURL:url,fileType:.mp4)
let input=AVAssetWriterInput(mediaType:.video,outputSettings:[AVVideoCodecKey:AVVideoCodecType.h264,AVVideoWidthKey:320,AVVideoHeightKey:240])
let adaptor=AVAssetWriterInputPixelBufferAdaptor(assetWriterInput:input,sourcePixelBufferAttributes:[kCVPixelBufferPixelFormatTypeKey as String:kCVPixelFormatType_32ARGB,kCVPixelBufferWidthKey as String:320,kCVPixelBufferHeightKey as String:240])
writer.add(input)
writer.startWriting();writer.startSession(atSourceTime:.zero)
for frame in 0..<90 {
 while !input.isReadyForMoreMediaData {Thread.sleep(forTimeInterval:0.005)}
 var pixel:CVPixelBuffer?
 CVPixelBufferCreate(kCFAllocatorDefault,320,240,kCVPixelFormatType_32ARGB,nil,&pixel)
 let buffer=pixel!
 CVPixelBufferLockBaseAddress(buffer,[])
 let bytes=CVPixelBufferGetBaseAddress(buffer)!.assumingMemoryBound(to:UInt8.self)
 let stride=CVPixelBufferGetBytesPerRow(buffer)
 for y in 0..<240 {for x in 0..<320 {let i=y*stride+x*4; bytes[i]=255;bytes[i+1]=UInt8((frame*3)%255);bytes[i+2]=UInt8(x%255);bytes[i+3]=UInt8(y%255)}}
 CVPixelBufferUnlockBaseAddress(buffer,[])
 adaptor.append(buffer,withPresentationTime:CMTime(value:Int64(frame),timescale:30))
}
input.markAsFinished()
let semaphore=DispatchSemaphore(value:0)
writer.finishWriting {semaphore.signal()}
semaphore.wait()
print(writer.status.rawValue, writer.error?.localizedDescription ?? "OK",url.path)
