package survarium.modes
{
   import flash.display.Bitmap;
   import flash.display.BitmapData;
   import flash.display.Sprite;
   import flash.filters.DropShadowFilter;
   import flash.text.TextField;
   import flash.text.TextFieldAutoSize;
   import flash.text.TextFormat;
   import scaleform.clik.layout.LayoutData;
   import survarium.constants.Faction;

   // Faction Wars: the local faction, named under the match timer while Tab is held (the owner,
   // 2026-12-17: "UI should make it obvious which faction you are on though when you tab in a
   // match"), its emblem over the name ("this should show icon too of the faction"). Nothing else in
   // the match says it once the countdown is over.
   public class FactionSide extends Sprite
   {
      // The emblems' box in the hud's units (1920 x 1080), about the name's line: the tallest (69 px)
      // fills it, at its own pixels at 2560 x 1440; the others keep the sizes the game gives them
      // beside it (the lobby's faction rank message).
      private static const EMBLEM_HEIGHT:Number = 52;
      private static const TALLEST:Number = 69;
      private static const EMBLEM_GAP:Number = 4;

      private var _emblem:Bitmap = new Bitmap();
      // The faction whose emblem _emblem holds.
      private var _faction:int = Faction.NONE;
      private var _caption:TextField = new TextField();
      private var _name:TextField = new TextField();
      // None: placed by show. Kept on Tab, the hud asks a kept part for it (HUD.keepLaidOut), as
      // ModeNotice's; without it the asking throws and the parts kept after this one (the chat, the
      // Tab list) stay hidden with the root (Ruffle: Error #1069).
      public var layoutData:LayoutData;

      // The whole format of `source`, as ModeNotice takes it: its font is embedded in one cut only.
      public function FactionSide(source:TextField)
      {
         mouseEnabled = mouseChildren = false;
         _emblem.filters = [shadow()];
         addChild(_emblem);
         var format:TextFormat = source.length > 0 ? source.getTextFormat() : source.defaultTextFormat;
         format.align = "center";
         format.color = 0xC8C8C8;
         format.size = 16;
         this.line(_caption,format,source.embedFonts);
         format.color = 0xFFFFFF;
         format.size = 34;
         this.line(_name,format,source.embedFonts);
         visible = false;
      }

      private static function shadow() : DropShadowFilter
      {
         return new DropShadowFilter(1,90,0,1,3,3,2);
      }

      // The game's own emblem of a faction of Faction Wars (bitmaps/FactionEmblem*.png).
      private static function emblemOf(faction:int) : BitmapData
      {
         switch(faction)
         {
            case Faction.SCAVENGERS:
               return new FactionEmblemScavengers();
            case Faction.BLACK_MARKET:
               return new FactionEmblemBlackMarket();
            case Faction.RENAISSANCE:
               return new FactionEmblemRenaissance();
            case Faction.BORDER:
               return new FactionEmblemBorder();
            default:
               return null;
         }
      }

      private function line(field:TextField, format:TextFormat, embedded:Boolean) : void
      {
         field.mouseEnabled = field.selectable = false;
         field.defaultTextFormat = format;
         field.embedFonts = embedded;
         field.autoSize = TextFieldAutoSize.CENTER;
         field.filters = [shadow()];
         addChild(field);
      }

      private function showEmblem(faction:int) : void
      {
         if(faction == _faction)
            return;
         if(_emblem.bitmapData != null)
            _emblem.bitmapData.dispose();
         _emblem.bitmapData = emblemOf(faction);
         _emblem.smoothing = true;
         _faction = faction;
         _emblem.scaleX = _emblem.scaleY = EMBLEM_HEIGHT / TALLEST;
         _emblem.x = -_emblem.width / 2;
         _emblem.y = (EMBLEM_HEIGHT - _emblem.height) / 2;
      }

      // `faction` (named `name`) under `top`, centred: its emblem, "Your faction", its name;
      // Faction.NONE hides it.
      public function show(caption:String, faction:int, name:String, screenWidth:Number, top:Number) : void
      {
         visible = faction != Faction.NONE;
         if(!visible)
            return;
         this.showEmblem(faction);
         _caption.text = caption;
         _name.text = name.toUpperCase();
         _caption.x = -_caption.width / 2;
         _caption.y = EMBLEM_HEIGHT + EMBLEM_GAP;
         _name.x = -_name.width / 2;
         _name.y = _caption.y + _caption.height - 4;
         x = screenWidth / 2;
         y = Math.max(65,top + 12);
      }
   }
}
