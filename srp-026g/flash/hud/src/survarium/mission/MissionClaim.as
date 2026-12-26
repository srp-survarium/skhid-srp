package survarium.mission
{
   import flash.geom.Point;

   // Something that asks for the line with the dart (MissionRanks).
   public class MissionClaim
   {
      // `grenade`, `down`, `breaking`, `calling`, or a kind of MissionEnemy.words.
      public var kind:String;
      // Who does it, or who fell: {name, place}, one but for mates who fell together.
      public var who:Array;
      // The mission's own words for what he does; "": the panel's.
      public var words:String;
      // Where, on the minimap's plane in metres (null: not known, no dart), and a floor above (1), below (-1) or
      // neither (0).
      public var at:Point;
      public var height:int;

      // MissionRanks' own: when it came, when it got the line it has now (NaN: it has none), and until when it is
      // to be read (NaN: not begun).
      public var came:Number = NaN;
      public var shown:Number = NaN;
      public var until:Number = NaN;

      public function MissionClaim(kind:String, name:String, at:Point, words:String = "", height:int = 0)
      {
         this.kind = kind;
         this.who = [{name:name,place:-1}];
         this.at = at;
         this.words = words;
         this.height = height;
      }

      public function get name() : String
      {
         return this.who[0].name;
      }
   }
}
