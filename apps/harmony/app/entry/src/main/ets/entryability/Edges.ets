/** The room the system's bars take at the top and the foot of the window, plus memory pressure events. */
@ObservedV2
export class Edges {
  @Trace top: number = 0;
  @Trace bottom: number = 0;
  @Trace memoryLevel: number = 0;
  @Trace memorySeq: number = 0;
}
