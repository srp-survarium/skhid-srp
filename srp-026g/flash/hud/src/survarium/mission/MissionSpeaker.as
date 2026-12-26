package survarium.mission
{
   import flash.display.Graphics;
   import flash.display.Shape;
   import flash.display.Sprite;
   import flash.text.TextField;
   import survarium.data.LocalizationData;

   // The small line over a caption's words: who speaks. A man the player hears himself is his name
   // alone; one by radio has the sign of waves before it and "by radio" behind it; a voice with no body
   // is the radio itself. Its middle is at x 0.
   public class MissionSpeaker extends Sprite
   {
      private static const NEAR:String = "n";
      private static const BY_RADIO:String = "r";
      private static const NO_BODY:String = "v";
      // The player hears the man himself, who speaks in a low voice.
      public static const LOW:String = "q";

      // The first two of an enemy: his name in the kill list's red.
      private static const FOE:String = "e";
      private static const FOE_BY_RADIO:String = "f";

      // How a speaker's words reach the player.
      public static const WAYS:Array = [NEAR,BY_RADIO,NO_BODY,LOW,FOE,FOE_BY_RADIO];

      // The name's letters over the match.
      public static const SIZE:Number = 23;
      private static const BY_RADIO_COLOUR:uint = 0x8E9793;
      // As the enemies' line with the dart (MissionEnemy).
      private static const FOE_COLOUR:uint = 0xF0505A;
      private static const GAP:Number = 3;
      // The waves take a letter's height of room before the name.
      private static const WAVES_WIDE:Number = SIZE;
      private static const WAVES_SIZE:Number = 0.72 * SIZE;
      private static const WAVES_BEFORE:Number = 0.78 * SIZE;

      private var _name:TextField;
      private var _byRadio:TextField;
      private var _waves:Shape = new Shape();

      public function MissionSpeaker(letters:MissionLetters, size:Number = SIZE)
      {
         _name = letters.field(size,MissionLetters.GREY);
         _byRadio = letters.field(size,BY_RADIO_COLOUR);
         drawWaves(_waves.graphics);
         _waves.filters = MissionLetters.edge();
         addChild(_name);
         addChild(_byRadio);
         addChild(_waves);
      }

      // `way`: one of WAYS.
      public function show(name:String, way:String) : void
      {
         var byRadio:Boolean = way == BY_RADIO || way == FOE_BY_RADIO;
         _name.text = way == NO_BODY ? LocalizationData.getName("st_srp_hud_radio") : name;
         // after the text: new text takes the field's own colour
         _name.textColor = way == FOE || way == FOE_BY_RADIO ? FOE_COLOUR : MissionLetters.GREY;
         _byRadio.text = byRadio ? LocalizationData.getName("st_srp_hud_by_radio") : "";
         _byRadio.visible = _waves.visible = byRadio;
         MissionLetters.centre(_name,byRadio ? (WAVES_WIDE - GAP - _byRadio.width) / 2 : 0);
         _byRadio.x = _name.x + _name.width + GAP;
         _waves.x = _name.x - WAVES_BEFORE;
         _waves.y = _name.height / 2 + 1;
      }

      public function get lineHeight() : Number
      {
         return _name.height;
      }

      // A dot and two waves to its right.
      private static function drawWaves(on:Graphics) : void
      {
         on.beginFill(MissionLetters.GREY);
         on.drawCircle(0,0,0.16 * WAVES_SIZE);
         on.endFill();
         on.lineStyle(0.15 * WAVES_SIZE,MissionLetters.GREY);
         for(var wave:int = 1; wave <= 2; wave++)
         {
            var radius:Number = 0.42 * WAVES_SIZE * wave;
            on.moveTo(radius * Math.cos(-0.8),radius * Math.sin(-0.8));
            for(var step:int = -3; step <= 4; step++)
            {
               on.lineTo(radius * Math.cos(0.2 * step),radius * Math.sin(0.2 * step));
            }
         }
      }
   }
}
