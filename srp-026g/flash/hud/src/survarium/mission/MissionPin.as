package survarium.mission
{
   import flash.geom.Point;

   // Where a goal's pin stands: nowhere, at a point of the map, or on a person, whom it follows.
   public class MissionPin
   {
      public static const NONE:MissionPin = new MissionPin();

      // At a point of the map, in metres.
      public static function at(x:Number, z:Number) : MissionPin
      {
         return new PointPin(x,z);
      }

      // On the person with that place in the match.
      public static function on(place:int) : MissionPin
      {
         return new PersonPin(place);
      }

      // In the minimap's coordinates (metres: x, -z), from the players' last update
      // (HUD.update_players; null before the first); null while it stands nowhere, or on a person whom
      // the game does not list there.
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
      _at = new Point(x,-z);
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
