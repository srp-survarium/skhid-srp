package survarium.mission
{
   import flash.geom.Point;

   // Where a goal's pin stands: nowhere, at a point of the map, or on a person, whom it follows.
   public class MissionPin
   {
      public static const NONE:MissionPin = new MissionPin();

      // At a point of the map, in metres.
      public static function at(x:Number, y:Number, z:Number) : MissionPin
      {
         return new PointPin(x,y,z);
      }

      // At a point of the map where a man works at a thing with lives: it stands out until he stops.
      public static function worked(x:Number, y:Number, z:Number) : MissionPin
      {
         return new PointPin(x,y,z,true);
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

      public function get isWorked() : Boolean
      {
         return false;
      }

      // What the game is told of it, for the pin in the world: nothing, the point's x, y and z, or the
      // person's place.
      public function get inWorld() : Array
      {
         return [];
      }
   }
}

import flash.geom.Point;
import survarium.mission.MissionPin;

class PointPin extends MissionPin
{
   private var _at:Point;
   private var _inWorld:Array;
   private var _isWorked:Boolean;

   public function PointPin(x:Number, y:Number, z:Number, isWorked:Boolean = false)
   {
      _at = new Point(x,-z);
      _inWorld = [x,y,z];
      _isWorked = isWorked;
   }

   override public function get isWorked() : Boolean
   {
      return _isWorked;
   }

   override public function get inWorld() : Array
   {
      return _inWorld;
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

   override public function get inWorld() : Array
   {
      return [_place];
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
