package survarium.mission
{
   import flash.geom.Point;

   // Where a goal's pin stands: nowhere, at a point of the map, or on a person, whom it follows.
   public class MissionPin
   {
      public static const NONE:MissionPin = new MissionPin();

      // A goal's line says "-", "<x>,<y>,<z>" in centimetres of the map, or "@<place>" with the
      // person's place in the match; null for anything else.
      public static function parse(field:String) : MissionPin
      {
         if(field == "-")
         {
            return NONE;
         }
         if(field.charAt(0) == "@")
         {
            var place:Number = MissionLines.whole(field.substr(1));
            return isNaN(place) ? null : new PersonPin(place);
         }
         var point:Array = field.split(",").map(centimetres);
         return point.length != 3 || point.some(isNotNumber) ? null : new PointPin(point[0],point[2]);
      }

      private static function centimetres(value:String, index:int, all:Array) : Number
      {
         return value.charAt(0) == "-" ? -MissionLines.whole(value.substr(1)) : MissionLines.whole(value);
      }

      private static function isNotNumber(value:Number, index:int, all:Array) : Boolean
      {
         return isNaN(value);
      }

      // In the minimap's coordinates (metres: x, -z), from the players' last update
      // (HUD.update_players; null before the first); null while it stands nowhere.
      public function onMap(players:Object) : Point
      {
         return null;
      }
   }
}

import flash.geom.Point;
import survarium.mission.MissionPin;

class PointPin extends MissionPin
{
   private var _at:Point;

   public function PointPin(x:Number, z:Number)
   {
      _at = new Point(x / 100,-z / 100);
   }

   override public function onMap(players:Object) : Point
   {
      return _at;
   }
}

class PersonPin extends MissionPin
{
   private var _place:int;

   public function PersonPin(place:int)
   {
      _place = place;
   }

   override public function onMap(players:Object) : Point
   {
      for each(var player:Object in players)
      {
         if(player.player_id == _place)
         {
            return new Point(player.player_pos_x,player.player_pos_y);
         }
      }
      return null;
   }
}
