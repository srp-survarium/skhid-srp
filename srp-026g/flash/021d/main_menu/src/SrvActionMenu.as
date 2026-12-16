package
{
   import flash.geom.Rectangle;
   import flash.text.TextField;
   import flash.text.TextFormat;
   import scaleform.clik.controls.Button;
   import scaleform.clik.data.DataProvider;
   import scaleform.clik.events.ButtonEvent;
   import survarium.menu.ActionMenu;

   public dynamic class SrvActionMenu extends ActionMenu
   {
      public var btn_close:Button;

      public function SrvActionMenu()
      {
         super();
         menu_buttons.autoSize = "none";
         menu_buttons.buttonWidth = 200;
         menu_buttons.direction = "vertical";
         menu_buttons.itemRendererName = "SvButton2";
         menu_buttons.spacing = 4;
         menu_buttons.focusable = true;
         background.scale9Grid = new Rectangle(9,40,208,156);
         btn_close.y = 0;
         label = new TextField();
         label.defaultTextFormat = new TextFormat("Calibri",18,0xc6d0d1,true,null,null,null,null,"center");
         label.embedFonts = true;
         label.mouseEnabled = label.selectable = false;
         label.width = background.width;
         label.height = 28;
         label.text = "Esc";
         addChild(label);
         btn_close.addEventListener(ButtonEvent.CLICK,dismiss);
         // ActionMenu registers these hooks, even for an account without codes.
         btnPromo = new SrvButtonPromo();
         tiledSprite = new TiledSprite();
      }

      override public function setData(buttons:Array, promoEnabled:Boolean) : void
      {
         validateNow();
         menu_buttons.dataProvider = new DataProvider(buttons);
         menu_buttons.height = buttons.length * 39;
         background.height = menu_buttons.height + menu_buttons.y + 5;
         label.y = Math.round((40 - label.textHeight - 4) / 2);
         // The game can change the number of actions after Layout measured
         // the original four-button menu. Centre the actual frame.
         height = background.height;
         if(stage && parent) y = Math.round((stage.stageHeight / parent.scaleY - height) / 2);
      }

      private function dismiss(e:ButtonEvent) : void { closeMe(); }
   }
}
