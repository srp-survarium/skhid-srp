package survarium.lobbypick
{
   import flash.display.BitmapData;
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.events.MouseEvent;
   import flash.external.ExternalInterface;
   import flash.geom.Rectangle;
   import flash.text.TextField;
   import flash.text.TextFormat;
   import flash.utils.getDefinitionByName;
   import scaleform.clik.events.ButtonEvent;
   import survarium.data.LocalizationData;
   import survarium.face.FaceChoice;
   import survarium.rooms.CardWindow;
   import survarium.rooms.RoomsLook;

   // One visit to the portrait can change both choices. Keep the existing
   // account requests, modal stack, Esc and match-load dismissal.
   public class LobbyWindow extends CardWindow
   {
      public static const PICK_BASE:int = 2095000000;
      private static const NAMES:Array = ["st_srp_lobby_room","st_srp_lobby_basement","st_srp_lobby_bunker","st_srp_lobby_hangar"];
      private static const PICTURES:Array = ["SrpLobbyRoom","SrpLobbyBasement","SrpLobbyBunker","SrpLobbyHangar"];
      private static const FACE_W:int = 126;
      private static const FACE_H:int = 162;
      private static const PAD:int = 20;
      private static const GAP:int = 10;
      private static const PANEL_W:int = 5 * FACE_W + 4 * GAP + 2 * PAD;
      private static const HEADER_H:int = 46;
      private static const SCENE_W:int = (PANEL_W - 2 * PAD - 3 * GAP) / 4;
      private static const SCENE_H:int = 90;
      private var choice:FaceChoice = FaceChoice.shared();
      private var pick:int = 1;
      private var faces:Array = [];
      private var scenes:Array = [];
      private var dismiss:ButtonCloseWindow2 = new ButtonCloseWindow2();
      private var pickerHeight:int;

      public function LobbyWindow()
      {
         super(FACE_W,FACE_H,0,16);
         name = "srpLobbyWindow";
         dismiss.addEventListener(ButtonEvent.CLICK,done);
         choice.addEventListener(Event.CHANGE,changed);
         addEventListener(MouseEvent.MOUSE_DOWN,route);
         addEventListener(Event.ADDED_TO_STAGE,shownOnStage);
         addEventListener(Event.REMOVED_FROM_STAGE,removed);
         LocalizationData.addCallback(rebuild,"st_srp_face");
      }

      private function shownOnStage(e:Event) : void
      {
         stage.addEventListener(Event.RESIZE,alignPicker,false,-3);
         alignPicker();
      }

      private function removed(e:Event) : void
      {
         stage.removeEventListener(Event.RESIZE,alignPicker);
      }

      private function alignPicker(e:Event = null) : void
      {
         if(!parent || !stage) return;
         var available:Number = stage.stageHeight / parent.scaleY;
         // Leave the central character visible while previewing each face.
         var middle:Number = stage.stageWidth / (2 * parent.scaleX);
         x = Math.max(12,Math.round(middle - 848));
         y = 124;
         scaleX = scaleY = Math.min(1,(available - 180) / pickerHeight,
            (middle - x - 146) / PANEL_W);
      }

      // Take the header and lower sheet from Players. Cropping out the
      // ranking strip keeps both headers and their corners the same size,
      // regardless of the number of face rows.
      private function pane(title:String, top:int, cardHeight:int) : int
      {
         var header:RoomDirectoryPlate = new RoomDirectoryPlate();
         var scale:Number = PANEL_W / header.width;
         header.scrollRect = new Rectangle(0,0,header.width,53);
         header.scaleX = scale;
         header.scaleY = HEADER_H / 53;
         header.y = top;
         addChild(header);

         var sheet:RoomDirectoryPlate = new RoomDirectoryPlate();
         var height:int = GAP + cardHeight + PAD;
         var crop:int = Math.min(530,Math.round(height / scale));
         sheet.scrollRect = new Rectangle(0,sheet.height - crop,sheet.width,crop);
         sheet.scaleX = scale;
         sheet.scaleY = height / crop;
         sheet.y = top + HEADER_H;
         addChild(sheet);
         caption(this,title,44,top + 5,PANEL_W - 88);
         pickerHeight = sheet.y + height;
         return sheet.y + GAP;
      }

      private function caption(host:Sprite, text:String, left:int, top:int, w:int) : void
      {
         var title:PanelTitle = new PanelTitle();
         var field:TextField = title.label;
         title.x = left;
         title.y = top;
         field.width = w;
         field.mouseEnabled = false;
         if(host == this)
         {
            var format:TextFormat = field.defaultTextFormat;
            format.align = "center";
            format.color = 0xcbc7bd;
            field.defaultTextFormat = format;
         }
         field.text = text;
         host.addChild(title);
      }

      private function rebuild(faceTitle:String) : void
      {
         while(numChildren) removeChildAt(0);

         faces = [];
         scenes = [];
         var top:int = 0;
         if(choice.count > 1)
         {
            var rows:int = Math.ceil(choice.count / 5);
            var cols:int = Math.ceil(choice.count / rows);
            top = pane(faceTitle,0,rows * (FACE_H + GAP) - GAP);
            for(var i:int = 0; i < choice.count; i++)
            {
               var row:int = Math.floor(i / cols);
               var inRow:int = Math.min(cols,choice.count - row * cols);
               var left:int = Math.round((PANEL_W - inRow * (FACE_W+GAP) + GAP) / 2);
               faces.push(card("face",i,"SrpFace"+i,left + i%cols * (FACE_W+GAP),top + row * (FACE_H+GAP),FACE_W,FACE_H));
            }
            top = pickerHeight + 8;
         }
         top = pane(LocalizationData.getName("st_srp_lobby_title"),top,SCENE_H);
         for(i = 0; i < NAMES.length; i++)
            scenes.push(card("lobby",i,PICTURES[i],PAD + i * (SCENE_W+GAP),top,SCENE_W,SCENE_H));

         dismiss.x = PANEL_W - 51;
         dismiss.y = 4;
         addChild(dismiss);
         markChoices();
         alignPicker();
      }

      private function card(kind:String, index:int, art:String, left:int, top:int, w:int, h:int) : Sprite
      {
         var tile:Sprite = new Sprite();
         tile.name = kind + index;
         tile.x = left;
         tile.y = top;
         tile.mouseChildren = false;
         tile.buttonMode = true;
         var picture:Class;
         try { picture = getDefinitionByName(art) as Class; }
         catch(missing:ReferenceError) { picture = null; }
         if(picture)
            tile.addChild(RoomsLook.card(new picture() as BitmapData,w,h));
         else
            caption(tile,kind == "face" ? LocalizationData.format("st_srp_face_card",index+1)
               : LocalizationData.getName(NAMES[index]),0,h/2-18,w);
         tile.addEventListener(MouseEvent.CLICK,clicked);
         tile.addEventListener(MouseEvent.ROLL_OVER,hover);
         tile.addEventListener(MouseEvent.ROLL_OUT,hover);
         addChild(tile);
         return tile;
      }

      private function hover(e:MouseEvent) : void
      {
         markChoices(e.type == MouseEvent.ROLL_OVER ? e.currentTarget as Sprite : null);
      }

      private function markChoices(over:Sprite = null) : void
      {
         for(var i:int = 0; i < faces.length; i++)
            outline(faces[i],FACE_W,FACE_H,i == choice.shown,over);
         for(i = 0; i < scenes.length; i++)
            outline(scenes[i],SCENE_W,SCENE_H,i + 1 == pick,over);
      }

      private function outline(tile:Sprite, w:int, h:int, selected:Boolean, over:Sprite) : void
      {
         tile.graphics.clear();
         tile.graphics.lineStyle(selected ? 3 : 1,selected ? 0xe7ae60 : tile == over ? 0xf0dfbb : 0x665f55);
         tile.graphics.beginFill(0x100e0b);
         tile.graphics.drawRect(-1,-1,w+2,h+2);
         tile.graphics.endFill();
         tile.alpha = selected || tile == over ? 1 : 0.81;
      }

      private function changed(e:Event) : void
      {
         if(faces.length != (choice.count > 1 ? choice.count : 0))
            rebuild(LocalizationData.getName("st_srp_face"));
         else markChoices();
      }

      // A squad guest's shown scene can be different from their own pick.
      public function state(saved:uint, shown:uint) : void
      {
         pick = saved;
         markChoices();
      }

      private function done(e:ButtonEvent) : void { close(); }
      private function clicked(e:MouseEvent) : void { choose(e.currentTarget as Sprite); }

      // Scaleform can deliver the press to the container.
      private function route(e:MouseEvent) : void
      {
         if(e.target != this) return;
         if(dismiss.getBounds(this).contains(e.localX,e.localY)) { close(); return; }
         for each(var tile:Sprite in faces.concat(scenes))
            if(tile.getBounds(this).contains(e.localX,e.localY)) { choose(tile); return; }
      }

      private function choose(tile:Sprite) : void
      {
         var face:int = faces.indexOf(tile);
         if(face >= 0)
         {
            if(face == choice.shown) return;
            RoomsLook.clickSound();
            choice.pick(face);
            return;
         }
         var scene:int = scenes.indexOf(tile) + 1;
         if(scene && scene != pick)
         {
            RoomsLook.clickSound();
            pick = scene;
            markChoices();
            ExternalInterface.call("request_players_range",PICK_BASE + scene,1);
         }
      }
   }
}
