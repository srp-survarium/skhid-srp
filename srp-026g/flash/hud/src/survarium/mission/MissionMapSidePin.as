package survarium.mission
{
   import survarium.controls.MinimapObjectBasix;

   // A pin beside the goal's on the minimaps: the game's base pin in white, placed as the goal's
   // (MissionMapPin).
   public class MissionMapSidePin extends MinimapObjectBasix
   {
      public function MissionMapSidePin()
      {
         addChild(MissionMapPin.picture());
      }
   }
}
