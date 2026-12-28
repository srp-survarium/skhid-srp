package survarium.mission
{
   import flash.utils.getTimer;

   // The clock by which the panel's times run, in ms: the movie's own, or a harness's.
   public class MissionNow
   {
      public static var ms:Function = getTimer;
   }
}
