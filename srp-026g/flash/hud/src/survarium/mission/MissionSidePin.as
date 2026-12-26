package survarium.mission
{
   // A pin beside the goal's: where it stands, what it is called, and whether it stands in the world too (else on the
   // maps alone).
   public class MissionSidePin
   {
      public static const NONE:MissionSidePin = new MissionSidePin(MissionPin.NONE,"");

      private var _pin:MissionPin;
      private var _label:String;
      private var _inWorld:Boolean;

      public function MissionSidePin(pin:MissionPin, label:String, inWorld:Boolean = false)
      {
         _pin = pin;
         _label = label;
         _inWorld = inWorld;
      }

      public function get inWorld() : Boolean
      {
         return _inWorld;
      }

      public function get pin() : MissionPin
      {
         return _pin;
      }

      public function get label() : String
      {
         return _label;
      }
   }
}
