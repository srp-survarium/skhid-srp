package survarium.controls
{
   import flash.display.DisplayObject;
   import flash.display.GradientType;
   import flash.display.Graphics;
   import flash.display.MovieClip;
   import flash.display.Shape;
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.geom.Matrix;
   import flash.text.TextField;
   import flash.text.TextFieldAutoSize;
   import flash.text.TextFormat;
   import survarium.data.LocalizationData;

   // The lobby plays offline (exe patch 389, docs/notes/offline-mode.md): the game signed in to
   // the server on the player's own computer, whose bot matches' rewards go to the account at the
   // next online play. Said in the top bar's notices under the player panel, first of them (the
   // server's maintenance and admin notices follow it), in their own plate (the admin notice's
   // symbol): OFFLINE in red by a red light and a red edge, the rewards' line under it. It stays for
   // as long as the lobby lives; it takes no press. Its height changes with its texts: CHANGE.
   public class OfflineNotice extends Sprite
   {
      private static const RED:uint = 0xE0533F;

      // The light's centre and radius, where the admin notice has its warning sign.
      private static const LIGHT_X:Number = 30;

      private static const LIGHT_R:Number = 7;

      private var _plate:MovieClip;

      private var _edge:Shape = new Shape();

      private var _light:Shape = new Shape();

      public function OfflineNotice()
      {
         super();
         mouseEnabled = false;
         mouseChildren = false;
         this._plate = new LabelMaintenceTopsAdmin();
         addChild(this._plate);
         // the admin notice's warning sign: our light in its place, level with the title
         for(var i:int = 0; i < this._plate.numChildren; i++)
         {
            var part:DisplayObject = this._plate.getChildAt(i);
            if(part != this._plate.background && part != this._plate.textFieldLabel && part != this._plate.textField)
            {
               part.visible = false;
            }
         }
         addChild(this._light);
         addChild(this._edge);
         LocalizationData.addCallback(this.texts,"st_srp_offline_badge");
      }

      // The texts, in the game's language (again when it gives them again).
      private function texts(value:* = null, value2:* = null) : void
      {
         var title:TextField = this._plate.textFieldLabel;
         var format:TextFormat = title.getTextFormat(0,Math.max(1,title.length));
         format.color = RED;
         title.defaultTextFormat = format;
         title.text = LocalizationData.getName("st_srp_offline_badge");
         var line:TextField = this._plate.textField;
         line.autoSize = TextFieldAutoSize.LEFT;
         line.text = LocalizationData.getName("st_srp_offline_rewards");
         this._plate.background.height = line.y + line.textHeight + 22;
         this.drawLight(Math.round(title.y + 2 + title.textHeight / 2));
         this._edge.graphics.clear();
         this._edge.graphics.beginFill(RED,1);
         this._edge.graphics.drawRect(this._plate.background.x,this._plate.background.y,3,this._plate.background.height);
         this._edge.graphics.endFill();
         dispatchEvent(new Event(Event.CHANGE));
      }

      // The light, its centre level with the title's text.
      private function drawLight(lightY:Number) : void
      {
         var g:Graphics = this._light.graphics;
         g.clear();
         var m:Matrix = new Matrix();
         m.createGradientBox(LIGHT_R * 4,LIGHT_R * 4,0,LIGHT_X - LIGHT_R * 2,lightY - LIGHT_R * 2);
         g.beginGradientFill(GradientType.RADIAL,[RED,RED],[0.35,0],[0,255],m);
         g.drawCircle(LIGHT_X,lightY,LIGHT_R * 2);
         g.endFill();
         g.beginFill(RED,1);
         g.drawCircle(LIGHT_X,lightY,LIGHT_R - 1);
         g.endFill();
         g.beginFill(0xFFB4A8,0.9);
         g.drawCircle(LIGHT_X - 2,lightY - 2,2);
         g.endFill();
      }

      // Its height on the bar (the notices under it are laid out from it).
      public function get plateHeight() : Number
      {
         return this._plate.background.y + this._plate.background.height;
      }
   }
}
