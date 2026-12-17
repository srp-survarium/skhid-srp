package survarium.controls
{
   import flash.display.MovieClip;
   
   public class MinimapObject extends MovieClip
   {
      
      public var xx:Number = 0;
      
      public var yy:Number = 0;
      
      public var rotation_value:Number = 0;
      
      public var index:int;
      
      public var updated:Boolean;

      // What Minimap last gave it (update_objects: its place before the edge; update_objectsRotation:
      // its rotation; NaN none yet): the same again is not written (#3629). Only Minimap writes them.
      public var placedX:Number = NaN;

      public var placedY:Number = NaN;

      public var turned:Number = NaN;
      
      public function MinimapObject()
      {
         super();
      }
   }
}

