package survarium.mission
{
   // A circle that a thing is to be searched in: its middle and radius in metres of the map.
   public class MissionCircle
   {
      public var x:Number;
      public var y:Number;
      public var z:Number;
      public var radius:Number;
      public var label:String;

      public function MissionCircle(x:Number, z:Number, radius:Number, label:String = "", y:Number = 0)
      {
         this.x = x;
         this.y = y;
         this.z = z;
         this.radius = radius;
         this.label = label;
      }

      // Its middle, where a mark stands while the circle is out of the map or Alt shows it in the world.
      public function get pin() : MissionPin
      {
         return MissionPin.at(x,y,z);
      }
   }
}
