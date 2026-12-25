package survarium.mission
{
   // A pin beside the goal's: where it stands and what it is called.
   public class MissionSidePin
   {
      public static const NONE:MissionSidePin = new MissionSidePin(MissionPin.NONE,"");

      private var _pin:MissionPin;
      private var _label:String;

      public function MissionSidePin(pin:MissionPin, label:String)
      {
         _pin = pin;
         _label = label;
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
