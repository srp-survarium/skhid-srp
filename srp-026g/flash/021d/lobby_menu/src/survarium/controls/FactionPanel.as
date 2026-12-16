package survarium.controls
{
   import survarium.Util;
   import flash.display.MovieClip;
   import flash.events.MouseEvent;
   import flash.geom.Rectangle;
   import flash.filters.GlowFilter;
   import flash.text.TextField;
   import flash.text.TextFormat;
   import survarium.data.LocalizationData;

   public class FactionPanel extends MovieClip
   {
      private var menu:TopMenu;
      private var badge:MovieClip;
      private var badgeTop:Number;
      private var title:TextField;
      private var rank:TextField;
      private var points:TextField;
      private var meter:TopPanelPlayerProgress = new TopPanelPlayerProgress();
      private var factionName:String;
      private var progress:Object;

      public function FactionPanel(panel:StatusPanel, menu:TopMenu)
      {
         super();
         this.menu = menu;
         name = "missions";
         x = 1473;
         mouseChildren = false;
         buttonMode = true;
         // Scaleform skips zero-alpha fills when hit testing.
         graphics.beginFill(0,0.01);
         graphics.drawRect(0,0,389,99);
         graphics.endFill();
         var player:MovieClip = panel.panel_player;
         badge = player.icon;
         addChild(badge);
         centerBadge();
         title = line(player.textFieldName.textField,18,8,267,24,0xb9b5b4);
         rank = line(player.textFieldLevel,18,38,245,15,0xb9b5b4);
         rank.name = "factionRank";
         points = line(player.textFieldLevel,18,38,245,15,0xc0ad8e,"right");
         points.name = "factionPoints";
         addChild(meter);
         meter.x = 12;
         meter.y = 62;
         meter.minimum = 0;
         meter.maximum = 100;
         meter.scaleX *= 254 / meter.getBounds(this).width;
         meter.mouseEnabled = false;
         addEventListener(MouseEvent.CLICK,open);
         addEventListener(MouseEvent.MOUSE_DOWN,press);
         addEventListener(MouseEvent.MOUSE_UP,press);
         addEventListener(MouseEvent.ROLL_OUT,press);
         LocalizationData.addCallback(localize,"choose_faction_label");
      }

      private function line(sample:TextField, left:int, top:int, w:int, size:int, colour:uint, align:String="left") : TextField
      {
         var field:TextField = new TextField();
         var fmt:TextFormat = sample.getTextFormat();
         fmt.align = align;
         fmt.color = colour;
         fmt.size = size;
         field.defaultTextFormat = fmt;
         field.embedFonts = sample.embedFonts;
         field.x = left;
         field.y = top;
         field.width = w;
         field.height = size + 12;
         field.selectable = false;
         addChild(field);
         return field;
      }

      private function fit(field:TextField, value:String) : void
      {
         var fmt:TextFormat = field.defaultTextFormat;
         field.text = value;
         while(field.textWidth + 4 > field.width && int(fmt.size) > 11)
         {
            fmt.size = int(fmt.size) - 1;
            field.setTextFormat(fmt);
         }
      }

      private function localize(value:String) : void
      {
         update();
      }

      // Each frame has different bounds. Centre the actual emblem in
      // the space after the meter, on the title and rank's optical centre.
      private function centerBadge() : void
      {
         var bounds:Rectangle = badge.getBounds(this);
         badge.x += Math.round(327 - bounds.x - bounds.width / 2);
         badge.y += Math.round(46 - bounds.y - bounds.height / 2);
         badgeTop = badge.y;
         refreshSelection();
      }

      private function press(e:MouseEvent) : void
      {
         refreshSelection(e.type == MouseEvent.MOUSE_DOWN);
      }

      public function refreshSelection(down:Boolean = false) : void
      {
         badge.y = badgeTop + (down ? 2 : 0);
         var active:Boolean = menu.getActiveWindow() == menu.QUESTS_INDEX;
         badge.filters = down || active ?
            [new GlowFilter(0xffb051,down ? 1 : .82,down ? 7 : 4,down ? 7 : 4,2)] : [];
      }

      private function open(e:MouseEvent) : void
      {
         menu.selectActiveWindow(menu.getActiveWindow() == menu.QUESTS_INDEX ? -1 : menu.QUESTS_INDEX);
      }

      public function set icon(id:int) : void
      {
         badge.gotoAndStop(id > 0 ? id + 1 : 1);
         badge.visible = true;
         centerBadge();
         if(id == 0) progress = null;
         update();
      }

      public function set faction(value:String) : void { factionName = value; update(); }
      public function set reputation(value:Object) : void { progress = value; update(); }

      private function update() : void
      {
         fit(title,factionName ? factionName : LocalizationData.getName("choose_faction_label"));
         meter.visible = rank.visible = points.visible = Boolean(factionName) && progress != null;
         if(meter.visible)
         {
            meter.value = progress.faction_progress;
            // The mission window uses styled text. The header takes bare numbers.
            var value:String = Util.getMoneyString(progress.faction_earned) + "/ " +
               Util.getMoneyString(progress.faction_required).slice(0,-1);
            points.width = 124;
            points.x = 139;
            fit(points,value);
            rank.width = 245 - (value ? Math.ceil(points.textWidth) + 14 : 0);
            fit(rank,String(progress.faction_rank || "").toUpperCase());
            if(progress.faction_prestige)
               rank.setTextFormat(new TextFormat(null,null,0xe9ba74),0,String(progress.faction_prestige).length);
         }
      }
   }
}
