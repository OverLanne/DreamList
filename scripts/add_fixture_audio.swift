import AVFoundation
import Foundation
// Creates a new test-only MP4 from generated video + WAV, never reads user media.
let args=CommandLine.arguments
precondition(args.count == 4,"video.wav inputs and new output required")
let destination=URL(fileURLWithPath:args[3])
precondition(!FileManager.default.fileExists(atPath:destination.path),"Output must not exist")
let composition=AVMutableComposition()
for (path,type) in [(args[1],AVMediaType.video),(args[2],AVMediaType.audio)] {
 let asset=AVURLAsset(url:URL(fileURLWithPath:path))
 let track=asset.tracks(withMediaType:type).first!
 let result=composition.addMutableTrack(withMediaType:type,preferredTrackID:kCMPersistentTrackID_Invalid)!
 try result.insertTimeRange(CMTimeRange(start:.zero,duration:CMTime(seconds:3,preferredTimescale:600)),of:track,at:.zero)
}
let export=AVAssetExportSession(asset:composition,presetName:AVAssetExportPresetHighestQuality)!
export.outputURL=destination;export.outputFileType = .mp4
let semaphore=DispatchSemaphore(value:0)
export.exportAsynchronously {semaphore.signal()}
semaphore.wait()
precondition(export.status == .completed,export.error?.localizedDescription ?? "Export failed")
let asset=AVURLAsset(url:destination)
precondition(asset.tracks(withMediaType:.audio).count == 1)
precondition(asset.tracks(withMediaType:.video).count == 1)
print("PASS H.264/AAC fixture:",destination.path)
