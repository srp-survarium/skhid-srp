package survarium.mission
{
   // A circle that a thing is to be searched in: its middle and radius in metres of the map.
   public class MissionCircle
   {
      public var x:Number;
      public var z:Number;
      public var radius:Number;

      public function MissionCircle(x:Number, z:Number, radius:Number)
      {
         this.x = x;
         this.z = z;
         this.radius = radius;
      }

      // Its middle, where a mark stands while the circle is out of the map.
      public function get pin() : MissionPin
      {
         return MissionPin.at(x,0,z);
      }
   }
}
